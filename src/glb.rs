use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl crate::Surface {
    pub fn to_mesh_data(&self) -> MeshData {
        let positions = self
            .vertices
            .iter()
            .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
            .collect();

        let mut indices = Vec::with_capacity(self.indices.len() * 3);
        for tri in &self.indices {
            indices.push(tri[0]);
            indices.push(tri[1]);
            indices.push(tri[2]);
        }

        MeshData { positions, indices }
    }
}

pub fn export_glb<P: AsRef<Path>>(path: P, mesh: &MeshData) -> io::Result<()> {
    // -------------------------------------------------------------
    // 1. Compute bounding box for accessor min/max
    // -------------------------------------------------------------
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];

    for p in &mesh.positions {
        min[0] = min[0].min(p[0]);
        min[1] = min[1].min(p[1]);
        min[2] = min[2].min(p[2]);

        max[0] = max[0].max(p[0]);
        max[1] = max[1].max(p[1]);
        max[2] = max[2].max(p[2]);
    }

    if mesh.positions.is_empty() {
        min = [0.0, 0.0, 0.0];
        max = [0.0, 0.0, 0.0];
    }

    // -------------------------------------------------------------
    // 2. Build Binary Buffer (indices first, then positions)
    // -------------------------------------------------------------
    let mut bin_data = Vec::new();

    // BufferView 0: Indices (UNSIGNED_INT = 4 bytes per component)
    let indices_offset = bin_data.len();
    for &idx in &mesh.indices {
        bin_data.extend_from_slice(&idx.to_le_bytes());
    }
    let indices_length = bin_data.len() - indices_offset;

    // BufferView 1: Positions (FLOAT = 4 bytes * 3 = 12 bytes per vertex)
    let positions_offset = bin_data.len();
    for p in &mesh.positions {
        bin_data.extend_from_slice(&p[0].to_le_bytes());
        bin_data.extend_from_slice(&p[1].to_le_bytes());
        bin_data.extend_from_slice(&p[2].to_le_bytes());
    }
    let positions_length = bin_data.len() - positions_offset;

    // Align binary buffer to 4 bytes with zero-padding (GLB requirement)
    while bin_data.len() % 4 != 0 {
        bin_data.push(0x00);
    }
    let total_bin_len = bin_data.len() as u32;

    // -------------------------------------------------------------
    // 3. Assemble JSON metadata chunk
    // -------------------------------------------------------------
    let json_text = format!(
        r#"{{"asset":{{"version":"2.0","generator":"ucad-engine"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"materials":[{{"name":"DefaultDoubleSided","doubleSided":true,"pbrMetallicRoughness":{{"baseColorFactor":[0.3,0.7,0.3,1.0],"roughnessFactor":0.6,"metallicFactor":0.0}}}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":1}},"indices":0,"material":0,"mode":4}}]}}],"accessors":[{{"bufferView":0,"byteOffset":0,"componentType":5125,"count":{},"type":"SCALAR"}},{{"bufferView":1,"byteOffset":0,"componentType":5126,"count":{},"type":"VEC3","min":[{},{},{}],"max":[{},{},{}]}}],"bufferViews":[{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34963}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}}],"buffers":[{{"byteLength":{}}}]}}"#,
        mesh.indices.len(),
        mesh.positions.len(),
        min[0], min[1], min[2],
        max[0], max[1], max[2],
        indices_offset, indices_length,
        positions_offset, positions_length,
        total_bin_len
    );

    let mut json_bytes = json_text.into_bytes();
    // Align JSON chunk to 4 bytes with trailing ASCII spaces (0x20)
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let json_len = json_bytes.len() as u32;

    // -------------------------------------------------------------
    // 4. Write GLB container header & chunks
    // -------------------------------------------------------------
    // Overall file size = 12 (GLB header) + 8 (JSON chunk header) + json_len + 8 (BIN chunk header) + total_bin_len
    let total_file_length = 12 + 8 + json_len + 8 + total_bin_len;

    let mut file = File::create(path)?;

    // GLB 12-byte Header
    file.write_all(b"glTF")?;                  // magic: 0x46546C67
    file.write_all(&2u32.to_le_bytes())?;       // version: 2
    file.write_all(&total_file_length.to_le_bytes())?;

    // Chunk 0: JSON (0x4E4F534A)
    file.write_all(&json_len.to_le_bytes())?;
    file.write_all(&0x4E4F534Au32.to_le_bytes())?;
    file.write_all(&json_bytes)?;

    // Chunk 1: BIN\0 (0x004E4942)
    file.write_all(&total_bin_len.to_le_bytes())?;
    file.write_all(&0x004E4942u32.to_le_bytes())?;
    file.write_all(&bin_data)?;

    Ok(())
}
