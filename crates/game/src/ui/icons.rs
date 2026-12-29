//! Small pictures, drawn from a few shapes each so that no image files are needed.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};
use sim::{BuildingKind, Gear, Recipe, ResourceKind, ShipPart, ShipUpgrade, SupplyKind, ToolKind};

const WOOD: Color32 = Color32::from_rgb(150, 98, 52);
const DARK: Color32 = Color32::from_rgb(84, 52, 28);
const STONE: Color32 = Color32::from_rgb(142, 140, 134);
const METAL: Color32 = Color32::from_rgb(176, 186, 196);
const RUST: Color32 = Color32::from_rgb(168, 84, 44);
const CLOTH: Color32 = Color32::from_rgb(226, 212, 176);
const ROPE: Color32 = Color32::from_rgb(200, 164, 100);
const SEA: Color32 = Color32::from_rgb(86, 164, 214);
const LEAF: Color32 = Color32::from_rgb(110, 160, 60);
const FIRE: Color32 = Color32::from_rgb(250, 140, 40);
const SPARK: Color32 = Color32::from_rgb(255, 220, 110);
const GLOW: Color32 = Color32::from_rgb(90, 235, 190);
const VENOM: Color32 = Color32::from_rgb(150, 210, 50);
const BONE: Color32 = Color32::from_rgb(232, 224, 200);
const RED: Color32 = Color32::from_rgb(214, 58, 44);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Icon {
    Resource(ResourceKind),
    Tool(ToolKind),
    Supply(SupplyKind),
    Gear(Gear),
    Upgrade(ShipUpgrade),
    Part(ShipPart),
    Building(BuildingKind),
    Heart,
    Stamina,
    Breath,
    Warmth,
    Cold,
    Warning,
    Ship,
    Hunger,
    Thirst,
    Mind,
    Bleeding,
    Poison,
    Note,
}

impl Icon {
    pub fn of(recipe: Recipe) -> Self {
        match recipe {
            Recipe::Tool(tool, _) => Self::Tool(tool),
            Recipe::Material(kind) => Self::Resource(kind),
            Recipe::Smelt => Self::Resource(ResourceKind::Iron),
            Recipe::Supply(kind) => Self::Supply(kind),
            Recipe::Gear(gear) => Self::Gear(gear),
            Recipe::Upgrade(upgrade) => Self::Upgrade(upgrade),
        }
    }
}

/// Coordinates from 0 to 1 inside a square, y down.
struct Brush<'a> {
    painter: &'a Painter,
    rect: Rect,
    fade: f32,
}

impl Brush<'_> {
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        let Rect { min, .. } = self.rect;
        pos2(
            min.x + x * self.rect.width(),
            min.y + y * self.rect.height(),
        )
    }

    /// A filled convex shape.
    fn fill(&self, points: &[(f32, f32)], color: Color32) {
        let points = points.iter().map(|p| self.at(*p)).collect();
        let edge = Stroke::new(
            self.rect.width() * 0.02,
            Color32::from_black_alpha(130).gamma_multiply(self.fade),
        );
        let color = color.gamma_multiply(self.fade);
        self.painter.add(Shape::convex_polygon(points, color, edge));
    }

    fn line(&self, points: &[(f32, f32)], width: f32, color: Color32) {
        let points: Vec<_> = points.iter().map(|p| self.at(*p)).collect();
        let size = self.rect.width();
        let shade = Color32::from_black_alpha(130).gamma_multiply(self.fade);
        self.painter.add(Shape::line(
            points.clone(),
            Stroke::new((width + 0.04) * size, shade),
        ));
        self.painter.add(Shape::line(
            points,
            Stroke::new(width * size, color.gamma_multiply(self.fade)),
        ));
    }

    fn dot(&self, at: (f32, f32), radius: f32, color: Color32) {
        let size = self.rect.width();
        let shade = Color32::from_black_alpha(130).gamma_multiply(self.fade);
        self.painter
            .circle_filled(self.at(at), (radius + 0.02) * size, shade);
        self.painter
            .circle_filled(self.at(at), radius * size, color.gamma_multiply(self.fade));
    }

    fn ring(&self, at: (f32, f32), radius: f32, width: f32, color: Color32) {
        let size = self.rect.width();
        let stroke = Stroke::new(width * size, color.gamma_multiply(self.fade));
        self.painter
            .circle_stroke(self.at(at), radius * size, stroke);
    }

    fn flame(&self, (x, y): (f32, f32), size: f32, color: Color32) {
        let drop = |s: f32| {
            [
                (x, y - 0.5 * s),
                (x + 0.17 * s, y - 0.12 * s),
                (x + 0.24 * s, y + 0.16 * s),
                (x + 0.12 * s, y + 0.38 * s),
                (x - 0.12 * s, y + 0.38 * s),
                (x - 0.24 * s, y + 0.16 * s),
                (x - 0.15 * s, y - 0.12 * s),
            ]
        };
        self.fill(&drop(size), color);
        self.fill(
            &drop(size * 0.5).map(|(px, py)| (px, py + 0.12 * size)),
            SPARK,
        );
    }

    /// A handle from the lower left to the upper right.
    fn handle(&self, color: Color32) {
        self.line(&[(0.18, 0.88), (0.74, 0.20)], 0.08, color);
    }
}

/// Draws an icon; `fade` below 1 makes it faint.
pub fn draw(painter: &Painter, rect: Rect, icon: Icon, fade: f32) {
    let brush = Brush {
        painter,
        rect,
        fade,
    };
    match icon {
        Icon::Resource(kind) => resource(&brush, kind),
        Icon::Tool(tool) => self::tool(&brush, tool),
        Icon::Supply(kind) => supply(&brush, kind),
        Icon::Gear(gear) => self::gear(&brush, gear),
        Icon::Upgrade(upgrade) => match upgrade {
            ShipUpgrade::Plating => {
                for y in [0.2, 0.42, 0.64] {
                    let plate = [(0.1, y), (0.9, y), (0.9, y + 0.17), (0.1, y + 0.17)];
                    brush.fill(&plate, METAL);
                    brush.dot((0.2, y + 0.08), 0.03, DARK);
                    brush.dot((0.8, y + 0.08), 0.03, DARK);
                }
            }
            ShipUpgrade::Windlass => {
                brush.fill(&[(0.1, 0.35), (0.9, 0.35), (0.9, 0.65), (0.1, 0.65)], WOOD);
                for x in [0.35, 0.5, 0.65] {
                    brush.line(&[(x, 0.32), (x + 0.04, 0.68)], 0.07, ROPE);
                }
                brush.line(&[(0.1, 0.15), (0.1, 0.85)], 0.07, DARK);
                brush.line(&[(0.9, 0.15), (0.9, 0.85)], 0.07, DARK);
            }
        },
        Icon::Part(part) => match part {
            ShipPart::Rudder => {
                brush.ring((0.5, 0.5), 0.27, 0.09, WOOD);
                for i in 0..4 {
                    let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    let (x, y) = (0.44 * cos, 0.44 * sin);
                    brush.line(&[(0.5 - x, 0.5 - y), (0.5 + x, 0.5 + y)], 0.05, WOOD);
                }
                brush.dot((0.5, 0.5), 0.1, ROPE);
            }
            ShipPart::Sail => {
                brush.line(&[(0.45, 0.06), (0.45, 0.94)], 0.06, WOOD);
                brush.fill(&[(0.5, 0.12), (0.9, 0.68), (0.5, 0.74)], CLOTH);
                brush.fill(&[(0.4, 0.22), (0.4, 0.74), (0.12, 0.70)], CLOTH);
                brush.line(&[(0.2, 0.90), (0.85, 0.90)], 0.07, DARK);
            }
            ShipPart::Engine => {
                for i in 0..4 {
                    let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    let (x, y) = (0.42 * cos, 0.42 * sin);
                    brush.line(&[(0.5 - x, 0.5 - y), (0.5 + x, 0.5 + y)], 0.15, METAL);
                }
                brush.dot((0.5, 0.5), 0.29, METAL);
                brush.dot((0.5, 0.5), 0.12, DARK);
            }
        },
        Icon::Building(kind) => building(&brush, kind),
        Icon::Heart => {
            brush.dot((0.32, 0.36), 0.20, RED);
            brush.dot((0.68, 0.36), 0.20, RED);
            brush.fill(&[(0.13, 0.45), (0.5, 0.32), (0.87, 0.45), (0.5, 0.9)], RED);
        }
        Icon::Stamina => {
            brush.fill(&[(0.62, 0.05), (0.22, 0.56), (0.48, 0.56)], SPARK);
            brush.fill(&[(0.38, 0.95), (0.78, 0.42), (0.50, 0.44)], SPARK);
        }
        Icon::Breath => {
            for (at, r) in [
                ((0.4, 0.62), 0.26),
                ((0.7, 0.32), 0.16),
                ((0.38, 0.16), 0.09),
            ] {
                brush.dot(at, r, Color32::from_rgb(120, 200, 240));
            }
        }
        Icon::Hunger => {
            brush.dot((0.36, 0.40), 0.26, RUST);
            brush.dot((0.46, 0.48), 0.24, RUST);
            brush.line(&[(0.56, 0.58), (0.80, 0.82)], 0.12, BONE);
            brush.dot((0.86, 0.80), 0.07, BONE);
            brush.dot((0.78, 0.88), 0.07, BONE);
        }
        Icon::Thirst => brush.flame((0.5, 0.52), 0.95, SEA),
        Icon::Mind => {
            brush.fill(
                &[
                    (0.04, 0.5),
                    (0.30, 0.26),
                    (0.70, 0.26),
                    (0.96, 0.5),
                    (0.70, 0.74),
                    (0.30, 0.74),
                ],
                BONE,
            );
            brush.dot((0.5, 0.5), 0.17, Color32::from_rgb(96, 84, 150));
            brush.dot((0.5, 0.5), 0.07, DARK);
        }
        Icon::Bleeding => {
            brush.flame((0.38, 0.46), 0.80, RED);
            brush.flame((0.72, 0.70), 0.44, RED);
        }
        Icon::Poison => {
            brush.dot((0.5, 0.42), 0.30, VENOM);
            brush.fill(
                &[(0.34, 0.62), (0.66, 0.62), (0.62, 0.86), (0.38, 0.86)],
                VENOM,
            );
            brush.dot((0.39, 0.42), 0.08, DARK);
            brush.dot((0.61, 0.42), 0.08, DARK);
        }
        Icon::Note => {
            brush.fill(
                &[(0.20, 0.10), (0.80, 0.14), (0.78, 0.90), (0.18, 0.86)],
                CLOTH,
            );
            for y in [0.30, 0.44, 0.58, 0.72] {
                brush.line(&[(0.30, y), (0.68, y + 0.01)], 0.03, DARK);
            }
        }
        Icon::Warmth => brush.flame((0.5, 0.52), 0.95, FIRE),
        Icon::Cold => {
            for i in 0..3 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
                let (x, y) = (0.4 * cos, 0.4 * sin);
                let ice = Color32::from_rgb(170, 220, 255);
                brush.line(&[(0.5 - x, 0.5 - y), (0.5 + x, 0.5 + y)], 0.07, ice);
            }
        }
        Icon::Warning => {
            brush.fill(&[(0.5, 0.08), (0.95, 0.9), (0.05, 0.9)], SPARK);
            brush.line(&[(0.5, 0.36), (0.5, 0.64)], 0.06, DARK);
            brush.dot((0.5, 0.77), 0.04, DARK);
        }
        Icon::Ship => {
            brush.fill(
                &[(0.05, 0.62), (0.95, 0.62), (0.80, 0.88), (0.20, 0.88)],
                WOOD,
            );
            brush.line(&[(0.5, 0.08), (0.5, 0.62)], 0.05, DARK);
            brush.fill(&[(0.54, 0.12), (0.86, 0.54), (0.54, 0.54)], CLOTH);
            brush.fill(&[(0.46, 0.20), (0.46, 0.54), (0.18, 0.54)], CLOTH);
        }
    }
}

fn resource(brush: &Brush, kind: ResourceKind) {
    match kind {
        ResourceKind::Wood => {
            for (y, color) in [(0.72, WOOD), (0.50, DARK), (0.30, WOOD)] {
                brush.line(&[(0.14, y), (0.86, y - 0.06)], 0.17, color);
                brush.dot((0.84, y - 0.06), 0.075, ROPE);
            }
        }
        ResourceKind::Stone => {
            brush.fill(
                &[
                    (0.12, 0.72),
                    (0.25, 0.34),
                    (0.55, 0.20),
                    (0.84, 0.42),
                    (0.88, 0.76),
                    (0.5, 0.86),
                ],
                STONE,
            );
        }
        ResourceKind::Fiber => {
            for x in [-0.28, -0.14, 0.0, 0.14, 0.28] {
                brush.line(
                    &[(0.5 + x * 0.2, 0.92), (0.5 + x, 0.14 + x.abs())],
                    0.05,
                    LEAF,
                );
            }
        }
        ResourceKind::Scrap => {
            brush.fill(
                &[(0.10, 0.50), (0.55, 0.22), (0.72, 0.48), (0.26, 0.80)],
                METAL,
            );
            brush.fill(
                &[(0.44, 0.60), (0.86, 0.42), (0.90, 0.70), (0.55, 0.88)],
                RUST,
            );
        }
        ResourceKind::Rope => {
            for r in [0.36, 0.26, 0.16] {
                brush.ring((0.5, 0.5), r, 0.085, ROPE);
            }
            brush.line(&[(0.82, 0.62), (0.92, 0.92)], 0.08, ROPE);
        }
        ResourceKind::Canvas => {
            brush.fill(
                &[(0.12, 0.26), (0.80, 0.16), (0.88, 0.70), (0.20, 0.84)],
                CLOTH,
            );
            brush.line(&[(0.16, 0.46), (0.83, 0.36)], 0.025, ROPE);
        }
        ResourceKind::Resin => {
            brush.flame((0.5, 0.52), 0.9, Color32::from_rgb(206, 128, 30));
        }
        ResourceKind::Coconut => {
            brush.dot((0.5, 0.52), 0.36, Color32::from_rgb(112, 74, 44));
            for (x, y) in [(0.42, 0.40), (0.58, 0.40), (0.50, 0.54)] {
                brush.dot((x, y), 0.035, Color32::from_rgb(40, 24, 14));
            }
        }
        ResourceKind::IronOre | ResourceKind::Coal => {
            let (stone, light, spots) = match kind {
                ResourceKind::Coal => (
                    Color32::from_rgb(38, 38, 44),
                    Color32::from_rgb(66, 66, 76),
                    Color32::from_rgb(150, 152, 168),
                ),
                _ => (
                    Color32::from_rgb(104, 98, 90),
                    Color32::from_rgb(140, 132, 120),
                    Color32::from_rgb(206, 104, 48),
                ),
            };
            let body = [
                (0.10, 0.62),
                (0.24, 0.28),
                (0.56, 0.14),
                (0.86, 0.38),
                (0.90, 0.68),
                (0.62, 0.88),
                (0.26, 0.84),
            ];
            brush.fill(&body, stone);
            brush.fill(
                &[(0.24, 0.28), (0.56, 0.14), (0.62, 0.44), (0.34, 0.52)],
                light,
            );
            for (x, y, size) in [(0.36, 0.40, 0.09), (0.66, 0.60, 0.11), (0.38, 0.70, 0.08)] {
                let gem = [
                    (x - size, y),
                    (x, y - size),
                    (x + size, y),
                    (x, y + size * 0.8),
                ];
                brush.fill(&gem, spots);
            }
        }
        ResourceKind::Bone => {
            brush.line(&[(0.24, 0.76), (0.76, 0.24)], 0.13, BONE);
            for at in [(0.16, 0.72), (0.28, 0.84), (0.72, 0.16), (0.84, 0.28)] {
                brush.dot(at, 0.10, BONE);
            }
        }
        ResourceKind::VenomGland => {
            brush.dot((0.5, 0.58), 0.30, VENOM);
            brush.dot((0.42, 0.50), 0.08, SPARK);
            brush.line(
                &[(0.5, 0.28), (0.60, 0.08)],
                0.09,
                Color32::from_rgb(120, 50, 90),
            );
        }
        ResourceKind::PhosphorGland => {
            brush.dot((0.5, 0.58), 0.30, GLOW);
            brush.dot((0.42, 0.50), 0.09, Color32::WHITE);
            brush.line(
                &[(0.5, 0.28), (0.38, 0.08)],
                0.09,
                Color32::from_rgb(40, 90, 110),
            );
        }
        ResourceKind::Plank => {
            for y in [0.24, 0.48, 0.72] {
                let board = [
                    (0.08, y),
                    (0.92, y - 0.05),
                    (0.92, y + 0.11),
                    (0.08, y + 0.16),
                ];
                brush.fill(&board, WOOD);
            }
        }
        ResourceKind::Iron => {
            brush.fill(
                &[(0.10, 0.74), (0.26, 0.40), (0.76, 0.40), (0.92, 0.74)],
                METAL,
            );
            brush.fill(
                &[(0.30, 0.44), (0.36, 0.30), (0.68, 0.30), (0.73, 0.44)],
                METAL,
            );
        }
        ResourceKind::Nails => {
            for (x, lean) in [(0.26, -0.06), (0.5, 0.0), (0.74, 0.06)] {
                brush.line(&[(x, 0.24), (x + lean, 0.86)], 0.06, METAL);
                brush.line(&[(x - 0.09, 0.22), (x + 0.09, 0.22)], 0.07, METAL);
            }
        }
        ResourceKind::Meat => {
            brush.line(&[(0.30, 0.70), (0.86, 0.18)], 0.09, BONE);
            brush.dot((0.86, 0.16), 0.08, BONE);
            brush.dot((0.38, 0.62), 0.30, Color32::from_rgb(168, 58, 48));
            brush.dot((0.33, 0.58), 0.12, Color32::from_rgb(222, 168, 146));
        }
        ResourceKind::Herb => {
            for (x, y) in [(0.24, 0.30), (0.76, 0.24), (0.18, 0.60), (0.80, 0.56)] {
                brush.line(&[(0.5, 0.82), (x, y)], 0.03, DARK);
                brush.flame((x, y), 0.34, LEAF);
            }
            brush.line(&[(0.5, 0.94), (0.5, 0.20)], 0.04, DARK);
            brush.flame((0.5, 0.20), 0.36, Color32::from_rgb(150, 196, 92));
        }
        ResourceKind::Pulley => {
            brush.line(&[(0.18, 0.5), (0.18, 0.95)], 0.05, ROPE);
            brush.line(&[(0.82, 0.5), (0.82, 0.95)], 0.05, ROPE);
            brush.dot((0.5, 0.46), 0.33, WOOD);
            brush.ring((0.5, 0.46), 0.22, 0.05, DARK);
            brush.dot((0.5, 0.46), 0.08, METAL);
        }
    }
}

fn tool(brush: &Brush, tool: ToolKind) {
    match tool {
        ToolKind::Axe => {
            brush.handle(WOOD);
            brush.fill(
                &[
                    (0.44, 0.22),
                    (0.66, 0.06),
                    (0.92, 0.34),
                    (0.80, 0.56),
                    (0.62, 0.40),
                ],
                STONE,
            );
            brush.line(&[(0.58, 0.26), (0.72, 0.38)], 0.05, ROPE);
        }
        ToolKind::Pickaxe => {
            brush.handle(WOOD);
            brush.line(
                &[(0.30, 0.16), (0.56, 0.16), (0.78, 0.30), (0.88, 0.62)],
                0.12,
                STONE,
            );
        }
        ToolKind::Spear => {
            brush.line(&[(0.10, 0.92), (0.70, 0.30)], 0.06, WOOD);
            brush.fill(&[(0.60, 0.28), (0.92, 0.06), (0.74, 0.42)], METAL);
            brush.line(&[(0.58, 0.32), (0.70, 0.42)], 0.05, ROPE);
        }
        ToolKind::Hammer => {
            brush.handle(WOOD);
            brush.fill(
                &[(0.42, 0.22), (0.60, 0.04), (0.94, 0.36), (0.76, 0.54)],
                METAL,
            );
        }
        ToolKind::Crossbow => {
            brush.line(&[(0.18, 0.86), (0.72, 0.30)], 0.09, WOOD);
            brush.line(&[(0.30, 0.16), (0.66, 0.24), (0.86, 0.68)], 0.07, DARK);
            brush.line(&[(0.30, 0.16), (0.46, 0.56), (0.86, 0.68)], 0.02, CLOTH);
        }
        ToolKind::Torch => {
            brush.line(&[(0.30, 0.94), (0.56, 0.46)], 0.09, WOOD);
            brush.flame((0.62, 0.30), 0.62, FIRE);
        }
        ToolKind::PhosphorTorch => {
            brush.line(&[(0.30, 0.94), (0.56, 0.46)], 0.09, WOOD);
            brush.flame((0.62, 0.30), 0.62, GLOW);
        }
    }
}

fn supply(brush: &Brush, kind: SupplyKind) {
    match kind {
        SupplyKind::Meal => {
            brush.dot((0.5, 0.52), 0.36, Color32::from_rgb(112, 74, 44));
            brush.dot((0.5, 0.48), 0.27, BONE);
            brush.dot((0.5, 0.48), 0.15, CLOTH);
        }
        SupplyKind::Roast => {
            brush.line(&[(0.30, 0.70), (0.86, 0.18)], 0.09, BONE);
            brush.dot((0.86, 0.16), 0.08, BONE);
            brush.dot((0.38, 0.62), 0.31, Color32::from_rgb(122, 66, 30));
            brush.dot((0.33, 0.57), 0.14, Color32::from_rgb(176, 104, 52));
        }
        SupplyKind::Bandage => {
            brush.line(&[(0.22, 0.5), (0.78, 0.5)], 0.42, CLOTH);
            brush.line(&[(0.5, 0.36), (0.5, 0.64)], 0.08, RED);
            brush.line(&[(0.36, 0.5), (0.64, 0.5)], 0.08, RED);
        }
        SupplyKind::Water => {
            brush.fill(
                &[(0.26, 0.30), (0.74, 0.30), (0.68, 0.92), (0.32, 0.92)],
                METAL,
            );
            brush.fill(
                &[(0.32, 0.40), (0.68, 0.40), (0.64, 0.86), (0.36, 0.86)],
                SEA,
            );
            brush.line(&[(0.24, 0.30), (0.76, 0.30)], 0.05, CLOTH);
        }
        SupplyKind::Antidote | SupplyKind::Tonic => {
            let drink = match kind {
                SupplyKind::Tonic => Color32::from_rgb(120, 104, 200),
                _ => LEAF,
            };
            brush.dot((0.5, 0.64), 0.30, METAL);
            brush.dot((0.5, 0.66), 0.24, drink);
            brush.line(&[(0.5, 0.40), (0.5, 0.18)], 0.16, METAL);
            brush.line(&[(0.40, 0.14), (0.60, 0.14)], 0.10, WOOD);
        }
        SupplyKind::Flare => {
            brush.line(&[(0.22, 0.90), (0.58, 0.44)], 0.16, RED);
            brush.line(&[(0.30, 0.80), (0.36, 0.72)], 0.17, CLOTH);
            brush.flame((0.68, 0.26), 0.52, SPARK);
        }
        SupplyKind::Bolt | SupplyKind::VenomBolt => {
            let tip = if kind == SupplyKind::Bolt {
                METAL
            } else {
                VENOM
            };
            for shift in [-0.16, 0.10] {
                brush.line(
                    &[(0.16 + shift + 0.1, 0.90), (0.66 + shift, 0.34)],
                    0.05,
                    WOOD,
                );
                let head = [
                    (0.58 + shift, 0.32),
                    (0.80 + shift, 0.14),
                    (0.72 + shift, 0.44),
                ];
                brush.fill(&head, tip);
            }
        }
    }
}

fn gear(brush: &Brush, gear: Gear) {
    match gear {
        Gear::Compass => {
            brush.dot((0.5, 0.5), 0.40, ROPE);
            brush.dot((0.5, 0.5), 0.31, CLOTH);
            brush.fill(&[(0.42, 0.52), (0.62, 0.22), (0.58, 0.54)], RED);
            brush.fill(&[(0.42, 0.48), (0.38, 0.78), (0.58, 0.50)], STONE);
        }
        Gear::Chart => {
            brush.fill(
                &[(0.10, 0.22), (0.90, 0.16), (0.88, 0.80), (0.12, 0.84)],
                CLOTH,
            );
            brush.line(
                &[(0.24, 0.66), (0.40, 0.44), (0.56, 0.56), (0.74, 0.32)],
                0.03,
                RUST,
            );
            brush.dot((0.74, 0.32), 0.05, RED);
        }
        Gear::WaterBag => {
            brush.dot((0.5, 0.60), 0.32, RUST);
            brush.line(&[(0.5, 0.30), (0.5, 0.14)], 0.14, DARK);
            brush.line(&[(0.24, 0.42), (0.5, 0.10), (0.76, 0.42)], 0.03, ROPE);
        }
        Gear::Crowbar => {
            brush.line(
                &[(0.16, 0.90), (0.66, 0.24), (0.80, 0.16), (0.90, 0.26)],
                0.09,
                RUST,
            );
            brush.line(&[(0.10, 0.84), (0.22, 0.94)], 0.07, METAL);
        }
        Gear::ClimbingRope => {
            for r in [0.34, 0.24] {
                brush.ring((0.44, 0.58), r, 0.08, ROPE);
            }
            brush.line(&[(0.66, 0.34), (0.84, 0.10)], 0.06, ROPE);
            brush.line(&[(0.74, 0.08), (0.94, 0.08), (0.92, 0.26)], 0.06, METAL);
        }
        Gear::WarmCoat => {
            brush.fill(
                &[(0.30, 0.16), (0.70, 0.16), (0.78, 0.90), (0.22, 0.90)],
                RUST,
            );
            brush.line(&[(0.28, 0.24), (0.10, 0.62)], 0.14, RUST);
            brush.line(&[(0.72, 0.24), (0.90, 0.62)], 0.14, RUST);
            brush.line(&[(0.5, 0.18), (0.5, 0.88)], 0.05, BONE);
        }
    }
}

fn building(brush: &Brush, kind: BuildingKind) {
    let stakes = |count: usize, color| {
        for i in 0..count {
            let x = 0.14 + 0.72 * i as f32 / (count - 1) as f32;
            let stake = [
                (x - 0.07, 0.9),
                (x - 0.07, 0.3),
                (x, 0.12),
                (x + 0.07, 0.3),
                (x + 0.07, 0.9),
            ];
            brush.fill(&stake, color);
        }
    };
    match kind {
        BuildingKind::Fence => {
            stakes(5, WOOD);
            brush.line(&[(0.05, 0.56), (0.95, 0.56)], 0.06, ROPE);
        }
        BuildingKind::ThornFence => {
            stakes(4, DARK);
            brush.line(&[(0.05, 0.75), (0.45, 0.30)], 0.05, METAL);
            brush.line(&[(0.50, 0.75), (0.95, 0.30)], 0.05, METAL);
        }
        BuildingKind::SpikeTrap => {
            brush.fill(
                &[(0.05, 0.80), (0.95, 0.80), (0.95, 0.92), (0.05, 0.92)],
                WOOD,
            );
            for x in [0.2, 0.4, 0.6, 0.8] {
                brush.fill(&[(x - 0.07, 0.80), (x, 0.30), (x + 0.07, 0.80)], METAL);
            }
        }
        BuildingKind::Torch => {
            brush.line(&[(0.5, 0.95), (0.5, 0.46)], 0.09, WOOD);
            brush.flame((0.5, 0.28), 0.55, FIRE);
        }
        BuildingKind::Campfire => {
            brush.flame((0.5, 0.42), 0.74, FIRE);
            brush.line(&[(0.15, 0.90), (0.85, 0.74)], 0.11, WOOD);
            brush.line(&[(0.15, 0.74), (0.85, 0.90)], 0.11, DARK);
        }
        BuildingKind::Bench => {
            brush.fill(
                &[(0.06, 0.40), (0.94, 0.40), (0.94, 0.54), (0.06, 0.54)],
                WOOD,
            );
            brush.line(&[(0.18, 0.56), (0.18, 0.92)], 0.09, DARK);
            brush.line(&[(0.82, 0.56), (0.82, 0.92)], 0.09, DARK);
            brush.line(&[(0.34, 0.34), (0.66, 0.24)], 0.06, METAL);
        }
        BuildingKind::Forge => {
            brush.fill(
                &[(0.14, 0.92), (0.22, 0.36), (0.78, 0.36), (0.86, 0.92)],
                STONE,
            );
            brush.fill(
                &[(0.40, 0.36), (0.42, 0.06), (0.60, 0.06), (0.62, 0.36)],
                STONE,
            );
            brush.flame((0.5, 0.68), 0.40, FIRE);
        }
        BuildingKind::CartographyTable => {
            brush.fill(
                &[(0.06, 0.52), (0.94, 0.52), (0.94, 0.62), (0.06, 0.62)],
                WOOD,
            );
            brush.line(&[(0.2, 0.64), (0.2, 0.92)], 0.07, DARK);
            brush.line(&[(0.8, 0.64), (0.8, 0.92)], 0.07, DARK);
            brush.fill(
                &[(0.20, 0.22), (0.76, 0.16), (0.82, 0.48), (0.22, 0.50)],
                CLOTH,
            );
            brush.line(&[(0.32, 0.42), (0.50, 0.30), (0.68, 0.34)], 0.03, RED);
        }
        BuildingKind::Tripwire => {
            brush.line(&[(0.14, 0.92), (0.14, 0.34)], 0.08, WOOD);
            brush.line(&[(0.86, 0.92), (0.86, 0.34)], 0.08, WOOD);
            brush.line(&[(0.14, 0.66), (0.86, 0.66)], 0.025, ROPE);
            for (x, y) in [(0.36, 0.40), (0.5, 0.28), (0.64, 0.40)] {
                brush.line(&[(0.5, 0.56), (x, y)], 0.04, RUST);
            }
        }
        BuildingKind::SteelTrap => {
            brush.ring((0.5, 0.56), 0.33, 0.07, METAL);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let tooth =
                    |r: f32, a: f32| (0.5 + r * (cos - a * sin), 0.56 + r * (sin + a * cos));
                brush.fill(
                    &[tooth(0.33, 0.2), tooth(0.14, 0.0), tooth(0.33, -0.2)],
                    METAL,
                );
            }
        }
        BuildingKind::PitchMoat => {
            brush.fill(
                &[
                    (0.08, 0.72),
                    (0.28, 0.58),
                    (0.72, 0.58),
                    (0.92, 0.72),
                    (0.72, 0.90),
                    (0.28, 0.90),
                ],
                Color32::from_rgb(38, 28, 24),
            );
            brush.flame((0.34, 0.46), 0.44, FIRE);
            brush.flame((0.64, 0.42), 0.54, FIRE);
        }
        BuildingKind::NoiseAlarm => {
            brush.line(&[(0.04, 0.22), (0.96, 0.22)], 0.03, ROPE);
            for x in [0.26, 0.70] {
                brush.line(&[(x, 0.22), (x, 0.46)], 0.02, ROPE);
                brush.fill(
                    &[
                        (x - 0.12, 0.46),
                        (x + 0.12, 0.46),
                        (x + 0.12, 0.84),
                        (x - 0.12, 0.84),
                    ],
                    METAL,
                );
            }
        }
        BuildingKind::Bait => {
            brush.line(&[(0.5, 0.95), (0.5, 0.40)], 0.08, WOOD);
            brush.dot((0.5, 0.34), 0.20, GLOW);
            brush.line(&[(0.24, 0.62), (0.76, 0.52)], 0.08, BONE);
        }
        BuildingKind::Tent => {
            brush.fill(&[(0.5, 0.14), (0.95, 0.88), (0.05, 0.88)], CLOTH);
            brush.fill(&[(0.5, 0.40), (0.64, 0.88), (0.36, 0.88)], DARK);
        }
        BuildingKind::Hammock => {
            brush.line(&[(0.10, 0.92), (0.10, 0.18)], 0.08, WOOD);
            brush.line(&[(0.90, 0.92), (0.90, 0.18)], 0.08, WOOD);
            brush.line(
                &[(0.10, 0.34), (0.32, 0.60), (0.68, 0.60), (0.90, 0.34)],
                0.13,
                CLOTH,
            );
        }
        BuildingKind::Generator => {
            brush.fill(
                &[(0.10, 0.40), (0.90, 0.40), (0.90, 0.88), (0.10, 0.88)],
                RUST,
            );
            brush.dot((0.36, 0.64), 0.15, METAL);
            brush.line(&[(0.74, 0.40), (0.74, 0.12)], 0.09, METAL);
            brush.fill(&[(0.70, 0.50), (0.58, 0.68), (0.70, 0.68)], SPARK);
        }
        BuildingKind::Spotlight => {
            brush.line(&[(0.40, 0.56), (0.22, 0.94)], 0.06, METAL);
            brush.line(&[(0.40, 0.56), (0.58, 0.94)], 0.06, METAL);
            brush.fill(
                &[(0.22, 0.34), (0.54, 0.22), (0.62, 0.54), (0.30, 0.60)],
                METAL,
            );
            brush.fill(
                &[(0.56, 0.24), (0.96, 0.08), (0.96, 0.66), (0.62, 0.52)],
                SPARK,
            );
        }
    }
}
