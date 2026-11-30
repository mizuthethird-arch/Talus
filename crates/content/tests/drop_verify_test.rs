use std::cell::RefCell;
use std::fs;
use talus_content::PackRegistry;
use talus_content::drops::{ContentDrops, NewsPlugin};
use talus_contract::{
    BlockKind, BlockPos, CommandInvocation, PlayerId, PlayerMessenger, PluginContext, WorldView,
};

struct World;
impl WorldView for World {
    fn block_at(&self, _position: BlockPos) -> BlockKind {
        BlockKind(0)
    }
}

#[derive(Default)]
struct Messages(RefCell<Vec<String>>);
impl PlayerMessenger for Messages {
    fn send_message(&self, _player: PlayerId, message: &str) {
        self.0.borrow_mut().push(message.to_string());
    }
}

#[test]
fn apply_check_news_roll_back_and_confirm_the_old_pack() {
    let root = std::env::temp_dir().join(format!("talus_drop_verify_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("manifests")).unwrap();
    for (version, id) in [(1, "alpha"), (2, "beta")] {
        fs::create_dir_all(root.join("packs").join(id)).unwrap();
        fs::write(
            root.join("packs").join(id).join("pack.manifest"),
            format!("id = {id}\nversion = 1.0.0\nname = {id}\n"),
        )
        .unwrap();
        fs::write(
            root.join(format!("manifests/{version}.manifest")),
            format!("version = {version}\ndate = 2026-11-0{version}\npack = {id}@1.0.0\nnews = Drop {id}\n"),
        )
        .unwrap();
    }
    let packs = PackRegistry::load_from_dir(&root.join("packs")).unwrap();
    let drops = ContentDrops::new(root.join("manifests"));
    let mut registry = PackRegistry::new();
    registry
        .register_plugin(&mut NewsPlugin::new(drops.clone()))
        .unwrap();
    let mut news = || {
        let (world, messages) = (World, Messages::default());
        let invocation = CommandInvocation {
            player: PlayerId(1),
            arguments: &[],
        };
        let context = PluginContext::new(&world, &messages);
        registry.dispatch_command("news", &invocation, &context);
        messages.0.into_inner()
    };

    drops.apply(1, &packs).unwrap();
    drops.apply(2, &packs).unwrap();
    assert_eq!(news(), ["News 2026-11-02 (drop 2)", "- Drop beta"]);

    drops.rollback(&packs).unwrap();
    assert_eq!(news(), ["News 2026-11-01 (drop 1)", "- Drop alpha"]);
    let restarted = ContentDrops::new(root.join("manifests"));
    let live_packs = restarted.live().unwrap().unwrap().packs;
    assert_eq!(
        live_packs.into_iter().collect::<Vec<_>>(),
        [("alpha".to_string(), "1.0.0".to_string())]
    );
    fs::remove_dir_all(root).unwrap();
}
