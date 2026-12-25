//! Pixel-art viewport and camera transforms, independent of the graphics backend.

pub const LOGICAL_WIDTH: f32 = 320.0;
pub const LOGICAL_HEIGHT: f32 = 180.0;
pub const TILE_SIZE: f32 = 64.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

impl Viewport {
    /// Fits the logical canvas without stretching it; unused space becomes letterboxing.
    pub fn fit(screen_width: f32, screen_height: f32) -> Self {
        let scale = (screen_width / LOGICAL_WIDTH)
            .min(screen_height / LOGICAL_HEIGHT)
            .max(0.0);
        Self {
            x: (screen_width - LOGICAL_WIDTH * scale) * 0.5,
            y: (screen_height - LOGICAL_HEIGHT * scale) * 0.5,
            scale,
        }
    }

    pub fn to_screen(self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y + y * self.scale)
    }

    pub fn to_logical(self, x: f32, y: f32) -> Option<(f32, f32)> {
        if self.scale <= 0.0 {
            return None;
        }
        let logical = ((x - self.x) / self.scale, (y - self.y) / self.scale);
        (logical.0 >= 0.0
            && logical.1 >= 0.0
            && logical.0 < LOGICAL_WIDTH
            && logical.1 < LOGICAL_HEIGHT)
            .then_some(logical)
    }
}

/// Converts a world-space position into logical screen coordinates around a camera target.
pub fn world_to_screen(
    world_x: f32,
    world_y: f32,
    camera_x: f32,
    camera_y: f32,
) -> (f32, f32) {
    (
        world_x - camera_x + LOGICAL_WIDTH * 0.5,
        world_y - camera_y + LOGICAL_HEIGHT * 0.5,
    )
}

#[cfg(test)]
mod tests {
    use super::{world_to_screen, Viewport, LOGICAL_HEIGHT, LOGICAL_WIDTH};

    #[test]
    fn viewport_preserves_aspect_ratio_and_centers_letterbox() {
        let viewport = Viewport::fit(1000.0, 600.0);
        assert_eq!(viewport.scale, 1000.0 / LOGICAL_WIDTH);
        assert_eq!(viewport.x, 0.0);
        assert!((viewport.y - 18.75).abs() < 0.001);
    }

    #[test]
    fn pointer_conversion_rejects_letterbox_and_maps_canvas() {
        let viewport = Viewport::fit(1000.0, 600.0);
        assert_eq!(viewport.to_logical(500.0, 10.0), None);
        let (x, y) = viewport.to_screen(160.0, 90.0);
        let logical = viewport.to_logical(x, y).unwrap();
        assert!((logical.0 - 160.0).abs() < 0.001);
        assert!((logical.1 - 90.0).abs() < 0.001);
        assert_eq!(LOGICAL_HEIGHT, 180.0);
    }

    #[test]
    fn camera_target_is_always_at_canvas_center() {
        assert_eq!(world_to_screen(120.0, 40.0, 120.0, 40.0), (160.0, 90.0));
        assert_eq!(world_to_screen(130.0, 20.0, 120.0, 40.0), (170.0, 70.0));
    }
}
