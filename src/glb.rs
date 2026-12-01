use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl crate::Surface {
    pub fn to_mesh_data(&self) -> MeshData {
        MeshData {
            positions: self.positions.clone(),
            colors: self.colors.clone(),
            indices: self.indices.iter().flat_map(|tri| tri.iter().copied()).collect(),
        }
    }
}

pub fn export_glb<P: AsRef<Path>>(path: P, mesh: &MeshData) -> io::Result<()> {
    let has_colors = if mesh.colors.is_empty() {
        false
    } else if mesh.colors.len() == mesh.positions.len() {
        true
    } else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Vertex colors length ({}) does not match positions length ({})",
                mesh.colors.len(),
                mesh.positions.len()
            ),
        ));
    };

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
    // 1b. Compute smooth area-weighted vertex normals
    // -------------------------------------------------------------
    let mut normals = vec![[0.0f32; 3]; mesh.positions.len()];
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 < mesh.positions.len() && i1 < mesh.positions.len() && i2 < mesh.positions.len() {
            let p0 = mesh.positions[i0];
            let p1 = mesh.positions[i1];
            let p2 = mesh.positions[i2];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let fn_vec = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            for idx in [i0, i1, i2] {
                normals[idx][0] += fn_vec[0];
                normals[idx][1] += fn_vec[1];
                normals[idx][2] += fn_vec[2];
            }
        }
    }
    for n in &mut normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-8 {
            n[0] /= len;
            n[1] /= len;
            n[2] /= len;
        } else {
            *n = [0.0, 1.0, 0.0];
        }
    }

    // -------------------------------------------------------------
    // 2. Build Binary Buffer (indices, positions, normals, optional colors)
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

    // BufferView 2: Normals (FLOAT = 4 bytes * 3 = 12 bytes per vertex)
    let normals_offset = bin_data.len();
    for n in &normals {
        bin_data.extend_from_slice(&n[0].to_le_bytes());
        bin_data.extend_from_slice(&n[1].to_le_bytes());
        bin_data.extend_from_slice(&n[2].to_le_bytes());
    }
    let normals_length = bin_data.len() - normals_offset;

    // BufferView 3: Vertex Colors (FLOAT = 4 bytes * 3 = 12 bytes per vertex)
    let colors_offset = bin_data.len();
    if has_colors {
        for c in &mesh.colors {
            bin_data.extend_from_slice(&c[0].to_le_bytes());
            bin_data.extend_from_slice(&c[1].to_le_bytes());
            bin_data.extend_from_slice(&c[2].to_le_bytes());
        }
    }
    let colors_length = bin_data.len() - colors_offset;

    // Align binary buffer to 4 bytes with zero-padding (GLB requirement)
    while bin_data.len() % 4 != 0 {
        bin_data.push(0x00);
    }
    let total_bin_len = bin_data.len() as u32;

    // -------------------------------------------------------------
    // 3. Assemble JSON metadata chunk
    // -------------------------------------------------------------
    let (base_color_factor, attributes_json, extra_accessor_json, extra_buffer_view_json) =
        if has_colors {
            (
                "[1.0,1.0,1.0,1.0]",
                r#"{"POSITION":1,"NORMAL":2,"COLOR_0":3}"#,
                format!(
                    r#",{{"bufferView":3,"byteOffset":0,"componentType":5126,"count":{},"type":"VEC3"}}"#,
                    mesh.colors.len()
                ),
                format!(
                    r#",{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}}"#,
                    colors_offset, colors_length
                ),
            )
        } else {
            (
                "[0.3,0.7,0.3,1.0]",
                r#"{"POSITION":1,"NORMAL":2}"#,
                String::new(),
                String::new(),
            )
        };

    let json_text = format!(
        r#"{{"asset":{{"version":"2.0","generator":"ucad-engine"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"materials":[{{"name":"DefaultDoubleSided","doubleSided":true,"pbrMetallicRoughness":{{"baseColorFactor":{},"roughnessFactor":0.6,"metallicFactor":0.0}}}}],"meshes":[{{"primitives":[{{"attributes":{},"indices":0,"material":0,"mode":4}}]}}],"accessors":[{{"bufferView":0,"byteOffset":0,"componentType":5125,"count":{},"type":"SCALAR"}},{{"bufferView":1,"byteOffset":0,"componentType":5126,"count":{},"type":"VEC3","min":[{},{},{}],"max":[{},{},{}]}},{{"bufferView":2,"byteOffset":0,"componentType":5126,"count":{},"type":"VEC3"}}{extra_acc}],"bufferViews":[{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34963}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}}{extra_bv}],"buffers":[{{"byteLength":{}}}]}}"#,
        base_color_factor,
        attributes_json,
        mesh.indices.len(),
        mesh.positions.len(),
        min[0], min[1], min[2],
        max[0], max[1], max[2],
        normals.len(),
        indices_offset, indices_length,
        positions_offset, positions_length,
        normals_offset, normals_length,
        total_bin_len,
        extra_acc = extra_accessor_json,
        extra_bv = extra_buffer_view_json,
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_export_glb_with_and_without_vertex_colors() {
        let dir = std::env::temp_dir();

        // With vertex colors
        let color_path = dir.join("test_vertex_colors.glb");
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            colors: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            indices: vec![0, 1, 2],
        };
        export_glb(&color_path, &mesh).expect("export with colors should succeed");

        let bytes = fs::read(&color_path).unwrap();
        assert_eq!(&bytes[0..4], b"glTF");
        let total_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        assert_eq!(total_len, bytes.len());

        let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        assert_eq!(&bytes[16..20], b"JSON");
        let json_str = std::str::from_utf8(&bytes[20..20 + json_len]).unwrap().trim();
        assert!(json_str.contains(r#""NORMAL":2"#));
        assert!(json_str.contains(r#""COLOR_0":3"#));
        assert!(json_str.contains(r#""baseColorFactor":[1.0,1.0,1.0,1.0]"#));

        let bin_header_off = 20 + json_len;
        let bin_len = u32::from_le_bytes(bytes[bin_header_off..bin_header_off + 4].try_into().unwrap()) as usize;
        assert_eq!(&bytes[bin_header_off + 4..bin_header_off + 8], b"BIN\0");
        // 3 indices * 4 + 3 positions * 12 + 3 normals * 12 + 3 colors * 12 = 12 + 36 + 36 + 36 = 120 bytes
        assert_eq!(bin_len, 120);
        assert_eq!(bin_header_off + 8 + bin_len, bytes.len());

        let bin_slice = &bytes[bin_header_off + 8..];
        // First normal starts at offset 48 (12 + 36): Z = +1.0
        let nz0 = f32::from_le_bytes(bin_slice[56..60].try_into().unwrap());
        assert!((nz0 - 1.0).abs() < 1e-6);
        // First color starts at offset 84 (12 + 36 + 36)
        let r0 = f32::from_le_bytes(bin_slice[84..88].try_into().unwrap());
        let g1 = f32::from_le_bytes(bin_slice[100..104].try_into().unwrap());
        let b2 = f32::from_le_bytes(bin_slice[116..120].try_into().unwrap());
        assert_eq!(r0, 1.0);
        assert_eq!(g1, 1.0);
        assert_eq!(b2, 1.0);

        let _ = fs::remove_file(&color_path);

        // Without vertex colors
        let no_color_path = dir.join("test_no_colors.glb");
        let mesh_no_color = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            colors: vec![],
            indices: vec![0, 1, 2],
        };
        export_glb(&no_color_path, &mesh_no_color).expect("export without colors should succeed");
        let bytes2 = fs::read(&no_color_path).unwrap();
        let json_len2 = u32::from_le_bytes(bytes2[12..16].try_into().unwrap()) as usize;
        let json_str2 = std::str::from_utf8(&bytes2[20..20 + json_len2]).unwrap().trim();
        assert!(json_str2.contains(r#""NORMAL":2"#));
        assert!(!json_str2.contains("COLOR_0"));
        assert!(json_str2.contains(r#""baseColorFactor":[0.3,0.7,0.3,1.0]"#));

        let _ = fs::remove_file(&no_color_path);
    }

    #[test]
    fn test_export_glb_mismatched_colors_error() {
        let path = std::env::temp_dir().join("test_bad_colors.glb");
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            colors: vec![[1.0, 0.0, 0.0]],
            indices: vec![0, 1, 2],
        };
        let err = export_glb(&path, &mesh).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }
}
