//! where the walls are
use super::Wall;

pub(crate) const WALLS: &[Wall] = &[
    Wall { stage: "FirstStage", scenario: 1, name: "DotWallA", at: [10850.0, 209.0, -14850.0], looks: 0.0, art: 0 },
    Wall { stage: "DownHillStage", scenario: 1, name: "DotWallB", at: [650.0, 28.0, -950.0], looks: 0.0, art: 4 },
    Wall { stage: "DesertRuinStage", scenario: 1, name: "DotWallC", at: [850.0, 4999.0, -7650.0], looks: 0.0, art: 1 },
    Wall { stage: "RopeClimbStage", scenario: 1, name: "DotWallD", at: [2750.0, 2734.0, 750.0], looks: 0.0, art: 2 },
    Wall { stage: "SkyChikuwaStage", scenario: 1, name: "DotWallF", at: [8150.0, -800.0, 1850.0], looks: 0.0, art: 4 },
    Wall { stage: "BridgePukupukuStage", scenario: 1, name: "DotWallG", at: [17250.0, 260.0, -6750.0], looks: 0.0, art: 3 },
    Wall { stage: "StopRotateStage", scenario: 1, name: "DotWallH", at: [3450.0, 3700.0, -14650.0], looks: 0.0, art: 0 },
    Wall { stage: "JumpFlipGeneratorStage", scenario: 1, name: "DotWallI", at: [-7150.0, 5950.0, -22150.0], looks: 0.0, art: 2 },
    Wall { stage: "SkyRotateBlockSpStage", scenario: 1, name: "DotWallJ", at: [16350.0, 2800.0, -12050.0], looks: 0.0, art: 5 },
];
