//! The only crate a content plugin may depend on.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickNumber(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockKind(pub u16);

pub enum GameEvent<'a> {
    PlayerJoin { player: PlayerId },
    PlayerLeave { player: PlayerId },
    Chat { player: PlayerId, message: &'a str },
    BlockBreak { player: PlayerId, position: BlockPos },
    BlockPlace { player: PlayerId, position: BlockPos },
}

pub trait EventHandler {
    fn on_event(&mut self, event: &GameEvent<'_>, context: &PluginContext<'_>);
}

pub trait TickHook {
    fn on_tick(&mut self, tick: TickNumber, context: &PluginContext<'_>);
}

pub trait WorldView {
    fn block_at(&self, position: BlockPos) -> BlockKind;
}

pub trait PlayerMessenger {
    fn send_message(&self, player: PlayerId, message: &str);
}

pub struct PluginContext<'a> {
    world: &'a dyn WorldView,
    players: &'a dyn PlayerMessenger,
}

impl<'a> PluginContext<'a> {
    pub fn new(world: &'a dyn WorldView, players: &'a dyn PlayerMessenger) -> Self {
        Self { world, players }
    }

    pub fn world(&self) -> &dyn WorldView {
        self.world
    }

    pub fn players(&self) -> &dyn PlayerMessenger {
        self.players
    }
}

pub trait Plugin {
    fn name(&self) -> &'static str;
    fn register(&mut self, registrar: &mut dyn PluginRegistrar);
}

pub struct CommandSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub usage: &'static str,
}

pub struct CommandInvocation<'a> {
    pub player: PlayerId,
    pub arguments: &'a [&'a str],
}

pub enum CommandResult {
    Handled,
    Unknown,
    Failed(&'static str),
}

pub trait CommandHandler {
    fn on_command(
        &mut self,
        invocation: &CommandInvocation<'_>,
        context: &PluginContext<'_>,
    ) -> CommandResult;
}

pub trait PluginRegistrar {
    fn on_event(&mut self, handler: Box<dyn EventHandler>);
    fn on_tick(&mut self, hook: Box<dyn TickHook>);
    fn command(&mut self, spec: CommandSpec, handler: Box<dyn CommandHandler>);
}
