// SPDX-License-Identifier: GPL-3.0-or-later
//! Box meshes whose texture coordinates follow world size.
//!
//! A stock cuboid maps every face to the full texture, which stretches a 40 m
//! wall into one giant block. Here texture coordinates are world positions
//! divided by the texture's world size, so neighbouring pieces line up and the
//! stones keep their real size. Tangents are written analytically so normal
//! maps light correctly.

use bevy::asset::RenderAssetUsages;
use bevy::math::Vec3;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};

/// Raw vertex data of a mesh, kept engine-free for testing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshData {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,
    /// Vertex normals.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates.
    pub uvs: Vec<[f32; 2]>,
    /// Tangents: direction of +U plus handedness in `w`.
    pub tangents: Vec<[f32; 4]>,
    /// Triangle list indices.
    pub indices: Vec<u32>,
}

/// One face: outward normal, world direction of +U, world direction of +V.
const FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y),
    (Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y),
    (Vec3::Z, Vec3::X, Vec3::NEG_Y),
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::NEG_Y),
    (Vec3::Y, Vec3::X, Vec3::Z),
    (Vec3::NEG_Y, Vec3::X, Vec3::NEG_Z),
];

/// Corner order of a face's two triangles, outwards for every face of
/// [`FACES`].
const OUTWARD: [u32; 6] = [0, 2, 1, 0, 3, 2];

/// Builds a box centred on the local origin with world-scaled UVs.
///
/// `origin` is the box centre in world space; it offsets the UVs so that
/// textures continue across neighbouring boxes. `tile` is the world size of
/// one texture repeat in metres.
pub fn box_data(half: Vec3, origin: Vec3, tile: f32) -> MeshData {
    let mut data = MeshData::default();
    for (n, u_dir, v_dir) in FACES {
        let base = data.positions.len() as u32;
        let hn = half.dot(n.abs());
        let hu = half.dot(u_dir.abs());
        let hv = half.dot(v_dir.abs());
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        // The shader builds the bitangent as w * cross(N, T). The painted
        // normal maps treat green as "up the image", i.e. towards -V.
        let w = cross_sign(n, u_dir, -v_dir);
        for (su, sv) in corners {
            let local = n * hn + u_dir * (su * hu) + v_dir * (sv * hv);
            let world = origin + local;
            data.positions.push(local.to_array());
            data.normals.push(n.to_array());
            data.uvs
                .push([world.dot(u_dir) / tile, world.dot(v_dir) / tile]);
            data.tangents.push([u_dir.x, u_dir.y, u_dir.z, w]);
        }
        // On every face of FACES, cross(U, V) points into the box, so the
        // corners above run clockwise seen from outside and this order
        // turns the triangles outwards.
        data.indices.extend(OUTWARD.iter().map(|i| base + i));
    }
    data
}

/// `+1.0` if `cross(a, b)` points along `c`, else `-1.0`.
fn cross_sign(a: Vec3, b: Vec3, c: Vec3) -> f32 {
    if a.cross(b).dot(c) >= 0.0 { 1.0 } else { -1.0 }
}

/// Converts vertex data into an engine mesh.
pub fn to_mesh(data: MeshData) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, data.uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, data.tangents)
    .with_inserted_indices(Indices::U32(data.indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: [f32; 3]) -> Vec3 {
        Vec3::from_array(a)
    }

    #[test]
    fn box_has_six_quads() {
        let d = box_data(Vec3::new(1.0, 2.0, 3.0), Vec3::ZERO, 1.0);
        assert_eq!(d.positions.len(), 24);
        assert_eq!(d.normals.len(), 24);
        assert_eq!(d.uvs.len(), 24);
        assert_eq!(d.tangents.len(), 24);
        assert_eq!(d.indices.len(), 36);
        for p in &d.positions {
            assert!((p[0].abs() - 1.0).abs() < 1e-6);
            assert!((p[1].abs() - 2.0).abs() < 1e-6);
            assert!((p[2].abs() - 3.0).abs() < 1e-6);
        }
    }

    #[test]
    fn every_face_has_u_cross_v_pointing_inwards() {
        // The one triangle order of `box_data` relies on this.
        for (n, u_dir, v_dir) in FACES {
            assert!(u_dir.cross(v_dir).abs_diff_eq(-n, 1e-6), "{n}");
        }
    }

    #[test]
    fn triangles_face_outwards() {
        let data = box_data(Vec3::new(0.5, 1.0, 2.0), Vec3::ZERO, 1.0);
        for tri in data.indices.chunks(3) {
            let p0 = v(data.positions[tri[0] as usize]);
            let p1 = v(data.positions[tri[1] as usize]);
            let p2 = v(data.positions[tri[2] as usize]);
            let geometric = (p1 - p0).cross(p2 - p0).normalize();
            let n = v(data.normals[tri[0] as usize]);
            assert!(geometric.abs_diff_eq(n, 1e-5), "{geometric} vs {n}");
        }
    }

    #[test]
    fn uvs_follow_world_size_and_origin() {
        let d = box_data(Vec3::new(2.0, 1.0, 0.5), Vec3::new(10.0, 0.0, 0.0), 2.0);
        // +Z face (indices 8..12): U along +X, V along -Y.
        let us: Vec<f32> = d.uvs[8..12].iter().map(|uv| uv[0]).collect();
        let vs: Vec<f32> = d.uvs[8..12].iter().map(|uv| uv[1]).collect();
        let span_u = us.iter().copied().fold(f32::MIN, f32::max)
            - us.iter().copied().fold(f32::MAX, f32::min);
        let span_v = vs.iter().copied().fold(f32::MIN, f32::max)
            - vs.iter().copied().fold(f32::MAX, f32::min);
        assert!((span_u - 2.0).abs() < 1e-6);
        assert!((span_v - 1.0).abs() < 1e-6);
        // World x of the first corner is 10 - 2 = 8 -> u = 4.
        assert!((d.uvs[8][0] - 4.0).abs() < 1e-6);
    }

    #[test]
    fn tangents_point_along_u_and_bitangent_up_the_image() {
        let d = box_data(Vec3::ONE, Vec3::ZERO, 1.0);
        for i in 0..24 {
            let n = v(d.normals[i]);
            let t = d.tangents[i];
            let tangent = Vec3::new(t[0], t[1], t[2]);
            assert!((tangent.dot(n)).abs() < 1e-6);
            let bitangent = n.cross(tangent) * t[3];
            // Moving along the bitangent must lower V.
            let face = i / 4;
            let (_, _, v_dir) = FACES[face];
            assert!(bitangent.abs_diff_eq(-v_dir, 1e-6), "face {face}");
        }
    }

    #[test]
    fn cross_sign_both_ways() {
        assert!((cross_sign(Vec3::X, Vec3::Y, Vec3::Z) - 1.0).abs() < f32::EPSILON);
        assert!((cross_sign(Vec3::Y, Vec3::X, Vec3::Z) + 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn converts_to_an_indexed_mesh() {
        let mesh = to_mesh(box_data(Vec3::ONE, Vec3::ZERO, 1.0));
        assert_eq!(mesh.count_vertices(), 24);
        assert_eq!(mesh.indices().map(Indices::len), Some(36));
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        assert!(mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_some());
    }
}
