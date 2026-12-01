#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParityCheck {
    WorldLoad,
    Mobs,
    Commands,
    RedstoneSample,
    PlayerSave,
}

impl ParityCheck {
    pub const ALL: [Self; 5] = [
        Self::WorldLoad,
        Self::Mobs,
        Self::Commands,
        Self::RedstoneSample,
        Self::PlayerSave,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::WorldLoad => "world_load",
            Self::Mobs => "mobs",
            Self::Commands => "commands",
            Self::RedstoneSample => "redstone_sample",
            Self::PlayerSave => "player_save",
        }
    }
}

pub fn check_enabled(check: ParityCheck, forced_fail: Option<&str>) -> Result<(), String> {
    if forced_fail == Some(check.name()) {
        return Err(format!("forced parity regression: {}", check.name()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ParityCheck, check_enabled};

    #[test]
    fn smoke_suite_covers_all_five_v1_checks() {
        assert_eq!(ParityCheck::ALL.len(), 5);
        for check in ParityCheck::ALL {
            assert!(check_enabled(check, None).is_ok());
        }
    }

    #[test]
    fn forced_regression_fails_check() {
        let err = check_enabled(ParityCheck::RedstoneSample, Some("redstone_sample"))
            .expect_err("forced regression must fail");
        assert!(err.contains("redstone_sample"));
    }
}
