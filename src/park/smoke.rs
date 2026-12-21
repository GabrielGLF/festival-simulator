//! One transparent draw for the fictional launch show. Camera-facing,
 //! depth-sorted billows keep the texture and avoid crossed-card overdraw.
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use std::f32::consts::TAU;

const N: usize = 12;

pub(super) fn mesh(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; N * 4]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0, 1.0, 1.0, 0.0]; N * 4]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].repeat(N),
    );
    mesh.insert_indices(Indices::U16(
        (0..N as u16)
            .flat_map(|i| [0, 1, 2, 0, 2, 3].map(|j| i * 4 + j))
            .collect(),
    ));
    let handle = meshes.add(mesh);
    crate::vertex_stream::register(&handle);
    handle
}

pub(super) fn draw(
    meshes: &mut Assets<Mesh>,
    handle: &Handle<Mesh>,
    pad: Vec3,
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    u: f32,
    alpha: f32,
) {
    let e = 1.0 - (1.0-u).powi(3);
    let mut cards = std::array::from_fn::<_, N, _>(|index| {
        let i = index as f32;
        let drift = (i * 7.736).sin();
        let angle = i * TAU / N as f32 + 0.40 + (u*1.2 + i*3.1).sin() * 0.15;
        let spread = (2.8 + e*18.2) * (0.84 + drift*0.18);
        let center = pad + Vec3::new(
            angle.cos()*spread + u*4.2,
            1.6 + e*(2.6 + drift*1.4),
            angle.sin()*spread - u*2.0,
        );
        let radius = (1.8 + e*6.3) * (1.04 + drift*0.17);
        (center, radius, drift, center.distance_squared(eye))
    });
    cards.sort_unstable_by(|a,b| b.3.total_cmp(&a.3));
    let Some(mesh) = crate::vertex_stream::mesh_mut(meshes, handle) else { return; };
    if let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for ((center, radius, drift, _), out) in cards.into_iter().zip(pos.chunks_exact_mut(4)) {
            let (s,c) = (drift * 0.23 + u * (drift * 0.22 + 0.1)).sin_cos();
            let x = (right*c + up*s) * radius;
            let y = (up*c - right*s) * radius * (0.66 + 0.24*e);
            out.copy_from_slice(&[
                (center-x-y).to_array(), (center+x-y).to_array(),
                (center+x+y).to_array(), (center-x+y).to_array(),
            ]);
        }
    }
    if let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
        for ((_, _, drift, _), out) in cards.into_iter().zip(colors.chunks_exact_mut(4)) {
            out.fill([1.0, 1.0, 1.0, alpha * (0.82 + 0.18*drift)]);
        }
    }
}
