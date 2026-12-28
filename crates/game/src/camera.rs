//! Camera maths, view frustum and the temporary fly camera.

use glam::{Mat4, Vec3, Vec4, Vec4Swizzles, camera::rh};
use winit::keyboard::KeyCode;

const VERTICAL_FOV: f32 = 60f32.to_radians();
const NEAR: f32 = 0.1;
/// Straight up or down has no defined heading, so pitch stops just short of it.
const MAX_PITCH: f32 = 89f32.to_radians();

const RADIANS_PER_MOUSE_COUNT: f32 = 0.002;
const FLY_SPEED: f32 = 20.0;
const FAST_FLY_SPEED: f32 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    /// Heading in radians: 0 looks along -Z and positive turns right, towards +X.
    pub yaw: f32,
    /// Radians above the horizon.
    pub pitch: f32,
}

impl Camera {
    pub fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            position,
            yaw,
            pitch: pitch.clamp(-MAX_PITCH, MAX_PITCH),
        }
    }

    /// A level camera at `position` whose heading points at `target`.
    pub fn facing(position: Vec3, target: Vec3) -> Self {
        let to = target - position;
        Self::new(position, to.x.atan2(-to.z), 0.0)
    }

    pub fn forward(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        Vec3::new(sin_yaw * cos_pitch, sin_pitch, -cos_yaw * cos_pitch)
    }

    /// Turns by a raw mouse delta. The delta already covers the time since the last event, so
    /// it must not be scaled by frame time.
    pub fn look(&mut self, (dx, dy): (f64, f64)) {
        *self = Self::new(
            self.position,
            self.yaw + dx as f32 * RADIANS_PER_MOUSE_COUNT,
            self.pitch - dy as f32 * RADIANS_PER_MOUSE_COUNT,
        );
    }

    /// World to clip space with reverse-Z: depth 1 at the near plane, 0 at infinity.
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        rh::proj::directx::perspective_infinite_reverse(VERTICAL_FOV, aspect, NEAR)
            * rh::view::look_to_mat4(self.position, self.forward(), Vec3::Y)
    }
}

/// The side and near planes of a view; an infinite projection has no far plane.
pub struct Frustum {
    /// `(normal, d)` with `normal.dot(p) + d >= 0` inside. Not normalized.
    planes: [Vec4; 5],
}

impl Frustum {
    pub fn new(view_proj: &Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| view_proj.row(i));
        Self {
            // Reverse-Z: the near plane is where z == w.
            planes: [w + x, w - x, w + y, w - y, w - z],
        }
    }

    /// Whether a box may be visible. Never rejects a visible box, but can accept one just
    /// outside a frustum corner.
    pub fn intersects(&self, min: Vec3, max: Vec3) -> bool {
        self.planes.iter().all(|plane| {
            let normal = plane.xyz();
            let farthest = Vec3::select(normal.cmpge(Vec3::ZERO), max, min);
            normal.dot(farthest) + plane.w >= 0.0
        })
    }
}

/// Which fly keys are held down.
#[derive(Debug, Default, Clone, Copy)]
pub struct FlyKeys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    fast: bool,
}

impl FlyKeys {
    pub fn set(&mut self, key: KeyCode, pressed: bool) {
        let held = match key {
            KeyCode::KeyW => &mut self.forward,
            KeyCode::KeyS => &mut self.back,
            KeyCode::KeyA => &mut self.left,
            KeyCode::KeyD => &mut self.right,
            KeyCode::Space => &mut self.up,
            KeyCode::ControlLeft => &mut self.down,
            KeyCode::ShiftLeft => &mut self.fast,
            _ => return,
        };
        *held = pressed;
    }

    /// Moves the camera for `dt` seconds. The speed is constant, so splitting the time into
    /// more frames ends at the same place.
    pub fn fly(&self, camera: &mut Camera, dt: f32) {
        let axis = |positive, negative| f32::from(i8::from(positive) - i8::from(negative));
        let forward = camera.forward();
        let right = Vec3::new(camera.yaw.cos(), 0.0, camera.yaw.sin());
        let direction = forward * axis(self.forward, self.back)
            + right * axis(self.right, self.left)
            + Vec3::Y * axis(self.up, self.down);
        let speed = if self.fast { FAST_FLY_SPEED } else { FLY_SPEED };
        camera.position += direction.normalize_or_zero() * speed * dt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASPECT: f32 = 16.0 / 9.0;

    fn project(camera: &Camera, point: Vec3) -> Vec3 {
        camera.view_proj(ASPECT).project_point3(point)
    }

    #[test]
    fn clip_space_is_y_up_right_handed_and_reverse_z() {
        let camera = Camera::new(Vec3::new(3.0, 4.0, 5.0), 0.0, 0.0);
        let at = |offset| project(&camera, camera.position + offset);

        let ahead = at(Vec3::NEG_Z * 10.0);
        assert!(ahead.x.abs() < 1e-5 && ahead.y.abs() < 1e-5);
        assert!(at(Vec3::new(1.0, 0.0, -10.0)).x > 0.0, "+X is on the right");
        assert!(at(Vec3::new(0.0, 1.0, -10.0)).y > 0.0, "+Y is up");

        assert!((at(Vec3::NEG_Z * NEAR).z - 1.0).abs() < 1e-5);
        assert!(at(Vec3::NEG_Z).z > at(Vec3::NEG_Z * 2.0).z);
        let far = at(Vec3::NEG_Z * 1e6).z;
        assert!((0.0..1e-6).contains(&far));
    }

    #[test]
    fn facing_puts_the_target_ahead() {
        for target in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::new(1.0, 0.0, -3.0)] {
            let camera = Camera::facing(Vec3::ZERO, target);
            assert!(camera.forward().distance(target.normalize()) < 1e-5);
        }
    }

    #[test]
    fn mouse_look_turns_the_expected_way_and_stops_before_vertical() {
        let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        camera.look((10.0, 10.0));
        assert!(camera.yaw > 0.0 && camera.pitch < 0.0);

        for dy in [1e6, -1e6] {
            camera.look((0.0, dy));
            assert_eq!(camera.pitch.abs(), MAX_PITCH);
            assert!(camera.view_proj(ASPECT).is_finite());
        }
    }

    #[test]
    fn flying_does_not_depend_on_frame_rate() {
        let mut keys = FlyKeys::default();
        for key in [KeyCode::KeyW, KeyCode::KeyD, KeyCode::Space] {
            keys.set(key, true);
        }
        let end = |fps: u32| {
            let mut camera = Camera::new(Vec3::ZERO, 0.7, -0.3);
            for _ in 0..fps {
                keys.fly(&mut camera, 1.0 / fps as f32);
            }
            camera.position
        };
        assert!((end(1).length() - FLY_SPEED).abs() < 1e-3);
        assert!(end(30).distance(end(1)) < 1e-2);
        assert!(end(144).distance(end(1)) < 1e-2);
    }

    #[test]
    fn opposite_and_released_keys_do_not_move() {
        let mut keys = FlyKeys::default();
        let mut camera = Camera::new(Vec3::ONE, 0.0, 0.0);
        keys.set(KeyCode::KeyW, true);
        keys.set(KeyCode::KeyS, true);
        keys.fly(&mut camera, 1.0);
        keys.set(KeyCode::KeyW, false);
        keys.set(KeyCode::KeyS, false);
        keys.fly(&mut camera, 1.0);
        assert_eq!(camera.position, Vec3::ONE);
    }

    #[test]
    fn frustum_rejects_boxes_outside_each_plane() {
        let camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        let frustum = Frustum::new(&camera.view_proj(ASPECT));
        let visible = |center: Vec3| frustum.intersects(center - 1.0, center + 1.0);

        assert!(visible(Vec3::NEG_Z * 10.0));
        assert!(visible(Vec3::NEG_Z * 1e5), "there is no far plane");
        assert!(visible(Vec3::ZERO), "the camera is inside the box");
        assert!(!visible(Vec3::Z * 10.0));
        for side in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y] {
            assert!(!visible(Vec3::NEG_Z * 10.0 + side * 30.0), "{side}");
        }
    }

    #[test]
    fn frustum_keeps_every_box_with_a_visible_point() {
        let mut seen = 0;
        for step in 0..4000 {
            // Low-discrepancy directions and distances around a tilted camera.
            let t = step as f32;
            let camera = Camera::new(Vec3::new(5.0, 80.0, -9.0), t * 0.11, (t * 0.07).sin());
            let offset = Vec3::new((t * 0.31).sin(), (t * 0.47).sin(), (t * 0.73).sin()) * 300.0;
            let point = camera.position + offset;
            let clip = camera.view_proj(ASPECT) * point.extend(1.0);
            let inside = clip.x.abs() <= clip.w && clip.y.abs() <= clip.w && clip.z <= clip.w;
            if inside {
                seen += 1;
                let frustum = Frustum::new(&camera.view_proj(ASPECT));
                // The visible point is one corner of a box extending away from it.
                let far = point + offset.signum() * 64.0;
                assert!(frustum.intersects(point.min(far), point.max(far)));
            }
        }
        assert!(seen > 100, "only {seen} points were visible");
    }
}
