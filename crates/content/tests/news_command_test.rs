use std::cell::RefCell;
use std::fs;
use talus_content::PackRegistry;
use talus_content::drops::{ContentDrops, NewsPlugin};
use talus_contract::{
    BlockKind, BlockPos, CommandInvocation, CommandResult, PlayerId, PlayerMessenger,
    PluginContext, WorldView,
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

fn run_news(label: &str, files: &[(&str, &str)]) -> (CommandResult, Vec<String>) {
    let root = std::env::temp_dir().join(format!("talus_news_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    for (name, body) in files {
        fs::write(root.join(name), body).unwrap();
    }
    let mut registry = PackRegistry::new();
    registry
        .register_plugin(&mut NewsPlugin::new(ContentDrops::new(root.clone())))
        .unwrap();
    let (world, messages) = (World, Messages::default());
    let invocation = CommandInvocation {
        player: PlayerId(1),
        arguments: &[],
    };
    let context = PluginContext::new(&world, &messages);
    let result = registry.dispatch_command("news", &invocation, &context);
    fs::remove_dir_all(root).unwrap();
    (result, messages.0.into_inner())
}

#[test]
fn shows_live_news_with_its_date() {
    let (result, messages) = run_news(
        "live",
        &[
            (
                "3.manifest",
                "version = 3\ndate = 2026-11-30\nnews = A\nnews = B",
            ),
            ("live", "current = 3\n"),
        ],
    );
    assert!(matches!(result, CommandResult::Handled));
    assert_eq!(messages, ["News 2026-11-30 (drop 3)", "- A", "- B"]);
}

#[test]
fn says_there_is_no_news_before_the_first_drop() {
    let (result, messages) = run_news("empty", &[]);
    assert!(matches!(result, CommandResult::Handled));
    assert_eq!(messages, ["No news yet."]);
}

#[test]
fn fails_with_a_generic_message_when_the_pointer_is_corrupt() {
    let (result, messages) = run_news("corrupt", &[("live", "current = nope\n")]);
    assert!(matches!(result, CommandResult::Failed("news unavailable")));
    assert_eq!(messages, ["News is unavailable right now."]);
}
