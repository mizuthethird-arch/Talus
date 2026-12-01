use std::collections::{HashMap, HashSet};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

pub mod boss;
pub mod drops;
pub mod entity;
pub mod loot;
pub mod lore;
pub mod quest;
pub mod structure;
pub mod validate;

pub use boss::{
    BossBarColor, BossBarDivision, BossBarView, BossDefinition, BossInstance, BossPhase, BossStore,
    DroppedItem, LootDrop, LootTable, parse_boss_definition,
};
pub use entity::{EntityTagStore, NameColor, NamedEntity};
pub use loot::{is_vanilla_item, validate_loot_table_vanilla};
pub use lore::lore_book;

pub use quest::{
    load_quests_from_dir, parse_quest_definition, ObjectiveKind, QuestDefinition, QuestError,
    QuestObjective, QuestProgressEvent, QuestState, QuestStore, QuestsCommandHandler,
    QuestsPlugin, WrittenBook,
};

pub fn on_quest_progress(
    store: &mut quest::QuestStore,
    player: talus_contract::PlayerId,
    event: &quest::QuestProgressEvent,
) -> bool {
    store.on_quest_progress(player, event)
}

use talus_contract::{
    CommandHandler, CommandInvocation, CommandResult, CommandSpec, EventHandler, GameEvent,
    Plugin, PluginContext, PluginRegistrar, TickHook, TickNumber,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackManifest {
    pub id: String,
    pub version: String,
    pub name: String,
    pub entry: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedPack {
    pub manifest: PackManifest,
    pub root: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackError {
    pub path: PathBuf,
    pub reason: String,
}

pub fn parse_manifest(input: &str) -> Result<PackManifest, String> {
    let mut id: Option<String> = None;
    let mut version: Option<String> = None;
    let mut name: Option<String> = None;
    let mut entry: Option<String> = None;
    let mut seen = HashSet::new();

    for (line_no, raw_line) in input.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            return Err(format!("line {}: expected key = value", line_no + 1));
        };
        let key = raw_key.trim();
        let val = raw_val.trim().trim_matches('"').to_string();
        if !seen.insert(key.to_string()) {
            return Err(format!("line {}: duplicate field '{key}'", line_no + 1));
        }
        if val.is_empty() {
            return Err(format!("line {}: field '{key}' cannot be empty", line_no + 1));
        }
        match key {
            "id" => id = Some(val),
            "version" => version = Some(val),
            "name" => name = Some(val),
            "entry" => entry = Some(val),
            _ => return Err(format!("line {}: unknown manifest field '{key}'", line_no + 1)),
        }
    }

    Ok(PackManifest {
        id: id.ok_or_else(|| "missing required field 'id'".to_string())?,
        version: version.ok_or_else(|| "missing required field 'version'".to_string())?,
        name: name.ok_or_else(|| "missing required field 'name'".to_string())?,
        entry,
    })
}

pub struct PackRegistry {
    packs: HashMap<String, LoadedPack>,
    errors: Vec<PackError>,
    event_handlers: Vec<Box<dyn EventHandler>>,
    tick_hooks: Vec<Box<dyn TickHook>>,
    commands: Vec<(CommandSpec, Box<dyn CommandHandler>)>,
}

impl Default for PackRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PackRegistry {
    pub fn new() -> Self {
        Self {
            packs: HashMap::new(),
            errors: Vec::new(),
            event_handlers: Vec::new(),
            tick_hooks: Vec::new(),
            commands: Vec::new(),
        }
    }

    pub fn load_from_dir(root: &Path) -> Result<Self, String> {
        let mut registry = Self::new();
        registry.reload(root)?;
        Ok(registry)
    }

    pub fn reload(&mut self, root: &Path) -> Result<(), String> {
        let (next_packs, next_errors) = scan_packs(root)?;
        self.packs = next_packs;
        self.errors = next_errors;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&LoadedPack> {
        self.packs.get(id)
    }

    pub fn len(&self) -> usize {
        self.packs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packs.is_empty()
    }

    pub fn errors(&self) -> &[PackError] {
        &self.errors
    }

    pub fn register_plugin(&mut self, plugin: &mut dyn Plugin) -> Result<(), String> {
        let mut registrar = HostRegistrar::default();
        let result = catch_unwind(AssertUnwindSafe(|| {
            plugin.register(&mut registrar);
        }));
        if result.is_err() {
            return Err(format!("plugin '{}' panicked during register", plugin.name()));
        }
        self.event_handlers.extend(registrar.event_handlers);
        self.tick_hooks.extend(registrar.tick_hooks);
        self.commands.extend(registrar.commands);
        Ok(())
    }

    pub fn dispatch_event(&mut self, event: &GameEvent<'_>, context: &PluginContext<'_>) -> usize {
        let mut failures = 0;
        for handler in &mut self.event_handlers {
            if catch_unwind(AssertUnwindSafe(|| handler.on_event(event, context))).is_err() {
                failures += 1;
            }
        }
        failures
    }

    pub fn dispatch_tick(&mut self, tick: TickNumber, context: &PluginContext<'_>) -> usize {
        let mut failures = 0;
        for hook in &mut self.tick_hooks {
            if catch_unwind(AssertUnwindSafe(|| hook.on_tick(tick, context))).is_err() {
                failures += 1;
            }
        }
        failures
    }

    pub fn dispatch_command(
        &mut self,
        name: &str,
        invocation: &CommandInvocation<'_>,
        context: &PluginContext<'_>,
    ) -> CommandResult {
        for (spec, handler) in &mut self.commands {
            if spec.name == name {
                return match catch_unwind(AssertUnwindSafe(|| {
                    handler.on_command(invocation, context)
                })) {
                    Ok(res) => res,
                    Err(_) => CommandResult::Failed("plugin command panicked"),
                };
            }
        }
        CommandResult::Unknown
    }
}

#[derive(Default)]
struct HostRegistrar {
    event_handlers: Vec<Box<dyn EventHandler>>,
    tick_hooks: Vec<Box<dyn TickHook>>,
    commands: Vec<(CommandSpec, Box<dyn CommandHandler>)>,
}

impl PluginRegistrar for HostRegistrar {
    fn on_event(&mut self, handler: Box<dyn EventHandler>) {
        self.event_handlers.push(handler);
    }

    fn on_tick(&mut self, hook: Box<dyn TickHook>) {
        self.tick_hooks.push(hook);
    }

    fn command(&mut self, spec: CommandSpec, handler: Box<dyn CommandHandler>) {
        self.commands.push((spec, handler));
    }
}

fn scan_packs(root: &Path) -> Result<(HashMap<String, LoadedPack>, Vec<PackError>), String> {
    let entries = fs::read_dir(root)
        .map_err(|err| format!("failed to read packs dir '{}': {err}", root.display()))?;

    let mut packs = HashMap::new();
    let mut errors = Vec::new();
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_dir())
        .collect();
    paths.sort();

    for pack_dir in paths {
        let manifest_path = pack_dir.join("pack.manifest");
        let raw = match fs::read_to_string(&manifest_path) {
            Ok(s) => s,
            Err(err) => {
                errors.push(PackError {
                    path: pack_dir,
                    reason: format!("missing or unreadable pack.manifest: {err}"),
                });
                continue;
            }
        };
        let manifest = match parse_manifest(&raw) {
            Ok(m) => m,
            Err(err) => {
                errors.push(PackError {
                    path: pack_dir,
                    reason: err,
                });
                continue;
            }
        };
        if packs.contains_key(&manifest.id) {
            errors.push(PackError {
                path: pack_dir,
                reason: format!("duplicate pack id '{}'", manifest.id),
            });
            continue;
        }
        packs.insert(
            manifest.id.clone(),
            LoadedPack {
                manifest,
                root: pack_dir,
            },
        );
    }

    Ok((packs, errors))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use talus_contract::{BlockKind, BlockPos, PlayerId, PlayerMessenger, WorldView};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("talus_content_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_pack(root: &Path, folder: &str, manifest: &str) {
        let dir = root.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pack.manifest"), manifest).unwrap();
    }

    #[test]
    fn loads_valid_pack_from_disk() {
        let root = temp_dir("load");
        write_pack(
            &root,
            "starter",
            "id = starter-pack\nversion = 1.0.0\nname = Starter Pack\n",
        );

        let registry = PackRegistry::load_from_dir(&root).unwrap();
        assert_eq!(registry.len(), 1);
        assert!(registry.errors().is_empty());
        assert_eq!(registry.get("starter-pack").unwrap().manifest.version, "1.0.0");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_unknown_manifest_field() {
        let err = parse_manifest("id = bad\nversion = 1.0.0\nname = Bad\nunknown = true\n")
            .unwrap_err();
        assert!(err.contains("unknown manifest field"));
    }

    #[test]
    fn rejects_duplicate_pack_id() {
        let root = temp_dir("dup");
        write_pack(&root, "a_pack", "id = same\nversion = 1.0.0\nname = First\n");
        write_pack(&root, "b_pack", "id = same\nversion = 2.0.0\nname = Second\n");

        let registry = PackRegistry::load_from_dir(&root).unwrap();
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.get("same").unwrap().manifest.name, "First");
        assert_eq!(registry.errors().len(), 1);
        assert!(registry.errors()[0].reason.contains("duplicate pack id"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn hot_reload_swaps_packs_atomically() {
        let root = temp_dir("reload");
        write_pack(&root, "p1", "id = alpha\nversion = 1.0.0\nname = Alpha\n");
        let mut registry = PackRegistry::load_from_dir(&root).unwrap();
        assert!(registry.get("alpha").is_some());

        fs::remove_dir_all(root.join("p1")).unwrap();
        write_pack(&root, "p2", "id = beta\nversion = 1.0.0\nname = Beta\n");
        registry.reload(&root).unwrap();

        assert!(registry.get("alpha").is_none());
        assert!(registry.get("beta").is_some());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn fault_isolation_keeps_valid_packs_when_one_pack_is_broken() {
        let root = temp_dir("fault");
        write_pack(&root, "good", "id = good\nversion = 1.0.0\nname = Good\n");
        write_pack(&root, "broken", "id = broken\nunknown_key = oops\n");

        let registry = PackRegistry::load_from_dir(&root).unwrap();
        assert_eq!(registry.len(), 1);
        assert!(registry.get("good").is_some());
        assert_eq!(registry.errors().len(), 1);

        let _ = fs::remove_dir_all(&root);
    }

    struct DummyWorld;
    impl WorldView for DummyWorld {
        fn block_at(&self, _position: BlockPos) -> BlockKind {
            BlockKind(0)
        }
    }

    struct DummyMessenger;
    impl PlayerMessenger for DummyMessenger {
        fn send_message(&self, _player: PlayerId, _message: &str) {}
    }

    struct PanickingHandler;
    impl EventHandler for PanickingHandler {
        fn on_event(&mut self, _event: &GameEvent<'_>, _context: &PluginContext<'_>) {
            panic!("boom");
        }
    }

    struct PanickingPlugin;
    impl Plugin for PanickingPlugin {
        fn name(&self) -> &'static str {
            "panicking"
        }

        fn register(&mut self, registrar: &mut dyn PluginRegistrar) {
            registrar.on_event(Box::new(PanickingHandler));
        }
    }

    #[test]
    fn fault_isolation_catches_panicking_plugin_handler() {
        let mut registry = PackRegistry::new();
        registry.register_plugin(&mut PanickingPlugin).unwrap();
        let world = DummyWorld;
        let players = DummyMessenger;
        let ctx = PluginContext::new(&world, &players);
        let failures = registry.dispatch_event(&GameEvent::PlayerJoin { player: PlayerId(1) }, &ctx);
        assert_eq!(failures, 1);
    }
}
