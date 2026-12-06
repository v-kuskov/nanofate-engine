//! Vector arithmetic shared by the geometry import and the geometry processor.

pub(crate) fn difference(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

pub(crate) fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

pub(crate) fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [
        left[1].mul_add(right[2], -left[2] * right[1]),
        left[2].mul_add(right[0], -left[0] * right[2]),
        left[0].mul_add(right[1], -left[1] * right[0]),
    ]
}

pub(crate) fn length(vector: [f32; 3]) -> f32 {
    dot(vector, vector).sqrt()
}

pub(crate) fn unit_vector(vector: [f32; 3]) -> [f32; 3] {
    let length = length(vector);
    match length > 0.0 {
        true => vector.map(|value| value / length),
        false => [0.0, 0.0, 1.0],
    }
}
