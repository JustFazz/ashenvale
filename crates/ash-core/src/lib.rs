//! Platform-independent gameplay primitives.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    /// Returns a normalized vector, or zero for a near-zero vector.
    pub fn normalized(self) -> Self {
        let length_squared = self.length_squared();
        if length_squared <= f32::EPSILON {
            return Self::ZERO;
        }

        let inverse_length = length_squared.sqrt().recip();
        Self::new(self.x * inverse_length, self.y * inverse_length)
    }
}

#[cfg(test)]
mod tests {
    use super::Vec2;

    #[test]
    fn zero_vector_normalizes_to_zero() {
        assert_eq!(Vec2::ZERO.normalized(), Vec2::ZERO);
    }

    #[test]
    fn normalization_produces_unit_length() {
        let normalized = Vec2::new(3.0, 4.0).normalized();
        assert!((normalized.length_squared() - 1.0).abs() < 1.0e-6);
    }
}
