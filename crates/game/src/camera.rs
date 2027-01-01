//! Camera maths and the view frustum.

use glam::{Mat4, Vec2, Vec3, Vec4, Vec4Swizzles, camera::rh};

const DEFAULT_FOV: f32 = 60f32.to_radians();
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
    /// How far the head leans to the right, in radians.
    pub roll: f32,
    /// Vertical field of view in radians.
    pub fov: f32,
}

impl Camera {
    pub fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            position,
            yaw,
            pitch: pitch.clamp(-MAX_PITCH, MAX_PITCH),
            roll: 0.0,
            fov: DEFAULT_FOV,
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

    /// Unit vectors to the right and up, as they are on the screen.
    fn sides(&self) -> [Vec3; 2] {
        let level = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        let up = level.cross(self.forward());
        let (sin, cos) = self.roll.sin_cos();
        [level * cos - up * sin, up * cos + level * sin]
    }

    /// Turns by a raw mouse delta. The delta already covers the time since the last event, so
    /// it must not be scaled by frame time.
    pub fn look(&mut self, (dx, dy): (f64, f64)) {
        self.yaw += dx as f32 * RADIANS_PER_MOUSE_COUNT;
        let pitch = self.pitch - dy as f32 * RADIANS_PER_MOUSE_COUNT;
        self.pitch = pitch.clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Flies for `dt` seconds. `movement` is right and forward along the view, `vertical` is up.
    /// The speed is constant, so splitting the time into more frames ends at the same place.
    pub fn fly(&mut self, movement: Vec2, vertical: f32, fast: bool, dt: f32) {
        let right = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        let direction = right * movement.x + self.forward() * movement.y + Vec3::Y * vertical;
        let speed = if fast { FAST_FLY_SPEED } else { FLY_SPEED };
        self.position += direction.normalize_or_zero() * speed * dt;
    }

    /// World to clip space with reverse-Z: depth 1 at the near plane, 0 at infinity.
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        rh::proj::directx::perspective_infinite_reverse(self.fov, aspect, NEAR)
            * rh::view::look_to_mat4(self.position, self.forward(), self.sides()[1])
    }

    /// Vectors `[right, up, forward]` such that `forward + right * x + up * y` points along the
    /// pixel at clip position `(x, y)`.
    pub fn rays(&self, aspect: f32) -> [Vec3; 3] {
        let forward = self.forward();
        let [right, up] = self.sides();
        let half_height = (self.fov / 2.0).tan();
        [right * half_height * aspect, up * half_height, forward]
    }

    /// Where a point is as seen from here: right and up in half screens per metre of depth, and
    /// the depth. Divide the first two by it for clip coordinates.
    pub fn see(&self, aspect: f32, at: Vec3) -> Vec3 {
        let forward = self.forward();
        let [right, up] = self.sides();
        let half_height = (self.fov / 2.0).tan();
        let to = at - self.position;
        Vec3::new(
            to.dot(right) / (half_height * aspect),
            to.dot(up) / half_height,
            to.dot(forward),
        )
    }

    /// Smallest sphere centred on the view axis that contains the view from the camera up to
    /// `reach` metres ahead. Returns the distance of its centre from the camera, and its radius.
    pub fn view_sphere(&self, aspect: f32, reach: f32) -> (f32, f32) {
        // Distance of a screen corner from the view axis, per metre ahead.
        let spread = (self.fov / 2.0).tan() * aspect.hypot(1.0);
        // Equally far from the camera and the far corners, unless the view is so wide that the
        // far corners alone decide.
        let center = (reach * (1.0 + spread * spread) / 2.0).min(reach);
        (center, (reach - center).hypot(reach * spread))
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
    fn rays_point_along_their_pixels() {
        let mut camera = Camera::new(Vec3::new(3.0, 40.0, 5.0), 2.2, -0.6);
        camera.roll = 0.7;
        let [right, up, forward] = camera.rays(ASPECT);
        for (x, y) in [(0.0, 0.0), (1.0, 1.0), (-1.0, 0.3), (0.2, -1.0)] {
            let at = project(
                &camera,
                camera.position + (forward + right * x + up * y) * 7.0,
            );
            assert!((at.truncate() - Vec2::new(x, y)).length() < 1e-4, "{at}");
        }
    }

    #[test]
    fn view_sphere_contains_the_view() {
        for aspect in [0.4, 1.0, ASPECT, 3.5] {
            let camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
            let (center, radius) = camera.view_sphere(aspect, 100.0);
            let [right, up, forward] = camera.rays(aspect);
            let corner = (forward + right + up) * 100.0;
            for point in [Vec3::ZERO, forward * 100.0, corner] {
                assert!(point.distance(forward * center) <= radius * 1.0001);
            }
        }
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
        let end = |fps: u32| {
            let mut camera = Camera::new(Vec3::ZERO, 0.7, -0.3);
            for _ in 0..fps {
                camera.fly(Vec2::ONE, 1.0, false, 1.0 / fps as f32);
            }
            camera.position
        };
        assert!((end(1).length() - FLY_SPEED).abs() < 1e-3);
        assert!(end(30).distance(end(1)) < 1e-2);
        assert!(end(144).distance(end(1)) < 1e-2);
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
