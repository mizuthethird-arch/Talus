use talus_contract::{
    CommandHandler, CommandInvocation, CommandResult, CommandSpec, GameEvent, Plugin,
    PluginContext, PluginRegistrar, TickHook, TickNumber,
};

pub struct SamplePlugin;

impl Plugin for SamplePlugin {
    fn name(&self) -> &'static str {
        "sample-plugin"
    }

    fn register(&mut self, registrar: &mut dyn PluginRegistrar) {
        registrar.on_event(Box::new(ChatEcho));
        registrar.on_tick(Box::new(TickCounter));
        registrar.command(
            CommandSpec {
                name: "sample",
                description: "Replies with a sample line.",
                usage: "/sample",
            },
            Box::new(SampleCommand),
        );
    }
}

pub struct ChatEcho;

impl talus_contract::EventHandler for ChatEcho {
    fn on_event(&mut self, event: &GameEvent<'_>, context: &PluginContext<'_>) {
        if let GameEvent::Chat { player, message } = event {
            context.players().send_message(*player, message);
        }
    }
}

pub struct TickCounter;

impl TickHook for TickCounter {
    fn on_tick(&mut self, tick: TickNumber, _context: &PluginContext<'_>) {
        let _ = tick;
    }
}

pub struct SampleCommand;

impl CommandHandler for SampleCommand {
    fn on_command(
        &mut self,
        invocation: &CommandInvocation<'_>,
        context: &PluginContext<'_>,
    ) -> CommandResult {
        context
            .players()
            .send_message(invocation.player, "sample command handled");
        CommandResult::Handled
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sample_plugin_depends_only_on_the_contract_crate() {
        let manifest = include_str!("../Cargo.toml");
        let mut in_dependencies = false;
        let mut declared = Vec::new();

        for line in manifest.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_dependencies = line == "[dependencies]";
                continue;
            }
            if in_dependencies && !line.is_empty() && !line.starts_with('#') {
                declared.push(line);
            }
        }

        assert_eq!(
            declared.len(),
            1,
            "expected exactly one dependency, got {declared:?}"
        );
        assert!(
            declared[0].starts_with("talus-contract"),
            "the only dependency must be talus-contract, got {:?}",
            declared[0]
        );
    }
}
