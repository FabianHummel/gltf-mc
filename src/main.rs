use std::collections::HashMap;
use std::fmt::{Display, Formatter};
use std::path::{Component, Path};
use argh::FromArgs;
use colored::Colorize;
use glam::{Mat4, Quat, Vec3};
use gltf::animation::util::ReadOutputs;
use gltf::{Animation, Skin};
use image::{GenericImage};
use rayon::prelude::*;
use to_snake_case::ToSnakeCase;
use serde::{Deserialize};

#[derive(FromArgs)]
/// A tool to convert .obj files into a format that can be used in Minecraft resource packs.
struct Args {
    /// path to the .glb
    #[argh(option)]
    glb: String,

    /// path to the texture file (png). If not provided, the texture will be extracted from the .glb file.
    #[argh(option)]
    texture: Option<String>,

    /// path where to save the output texture(s) to
    #[argh(option)]
    output_texture: String,

    /// path where to save the output model definition(s) to
    #[argh(option)]
    output_model: String,

    /// namespace reference for the output texture (optional, if not provided, the texture path will be used instead)
    #[argh(option)]
    texture_namespace: Option<String>,
}

#[derive(Deserialize)]
struct GltfMcExtra {
    gltfmc_marker: u8,
}

impl Display for GltfMcExtra {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "   - {}: {}", "gltfmc_marker".italic(), self.gltfmc_marker.to_string().cyan())
    }
}

const POW_2_23: f32 = 8388608.0; // 2^23
const POW_2_16: f32 = 65536.0;   // 2^16

pub fn main() {
    // parse command line arguments
    let args: Args = argh::from_env();
    let glb_path = Path::new(&args.glb);
    let texture_path = args.texture.as_ref().map(|s| Path::new(s));
    let output_texture_path = Path::new(&args.output_texture).with_extension("");
    let output_model_path = Path::new(&args.output_model).with_extension("");

    let (glb, buffers, _) = gltf::import(&glb_path).expect("Failed to open .glb file");

    let image_data = if let Some(texture_path) = texture_path {
        image::open(texture_path)
            .expect("Failed to read provided .png file")
            .into_rgba8()
    } else {
        let gltf_image = glb.images().next()
            .expect("Expected at least one image in the .glb file.");

        let image_data = gltf::image::Data::from_source(gltf_image.source(), None, &buffers)
            .expect("Failed to read image data from the .glb file.");

        image::ImageBuffer::from_raw(image_data.width, image_data.height, image_data.pixels)
            .expect("Failed to read image data from .glb texture")
    };


    println!("{}", "Model information:".bold());

    let num_animations = glb.animations().len() as u32;
    println!(" · Animations: {}", num_animations.to_string().cyan().bold());
    for animation in glb.animations() {
        println!("   - {}", animation.name().map(|str| str.to_string().cyan()).unwrap_or("Unnamed".italic()));
    };

    let indices = glb.meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter_map(|primitive| primitive
            .reader(|buffer| Some(&buffers[buffer.index()]))
            .read_indices()
            .map(|iter| iter.into_u32()))
        .flatten()
        .collect::<Vec<_>>();

    let num_faces = indices.len() as u32 / 3;
    let uv_height = num_faces.div_ceil(image_data.width());
    println!(" · Faces: {}", num_faces.to_string().cyan().bold());

    let num_indices = indices.len() as u32;
    let vi_height = num_indices.div_ceil(image_data.width());
    println!(" · Indices: {}", num_indices.to_string().cyan().bold());

    let positions = glb.meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter_map(|primitive| primitive
            .reader(|buffer| Some(&buffers[buffer.index()]))
            .read_positions())
        .flatten()
        .collect::<Vec<_>>();

    let num_positions = positions.len() as u32;
    let vp_height = (num_positions * 3).div_ceil(image_data.width()); // 3x f32 -> 3x pixels
    println!(" · Positions: {}", num_positions.to_string().cyan().bold());

    let uvs = glb.meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter_map(|primitive| primitive
            .reader(|buffer| Some(&buffers[buffer.index()]))
            .read_tex_coords(0)
            .map(|iter| iter.into_f32()))
        .flatten()
        .collect::<Vec<_>>();

    let num_uvs = uvs.len() as u32;
    let vt_height = (num_uvs * 2).div_ceil(image_data.width()); // 2x f32 -> 2x pixels
    println!(" · UV Coordinates: {}", num_uvs.to_string().cyan().bold());

    let normals = glb.meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter_map(|primitive| primitive
            .reader(|buffer| Some(&buffers[buffer.index()]))
            .read_normals())
        .flatten()
        .collect::<Vec<_>>();

    let num_normals = normals.len() as u32;
    let vn_height = (num_normals * 3).div_ceil(image_data.width()); // 3x f32 -> 3x pixels
    println!(" · Normals: {}", num_normals.to_string().cyan().bold());

    let joints = glb.meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter_map(|primitive| primitive
            .reader(|buffer| Some(&buffers[buffer.index()]))
            .read_joints(0)
            .map(|iter| iter.into_u16().map(|x| x.map(|x| x as u8))))
        .flatten()
        .collect::<Vec<_>>();

    let num_joints = joints.len() as u32;
    let vj_height = num_joints.div_ceil(image_data.width()); // 4x u8 -> 1x pixel
    println!(" · Joints: {}", num_joints.to_string().cyan().bold());

    let weights = glb.meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter_map(|primitive| primitive
            .reader(|buffer| Some(&buffers[buffer.index()]))
            .read_weights(0)
            .map(|iter| iter.into_u8()))
        .flatten()
        .collect::<Vec<_>>();

    let num_weights = weights.len() as u32;
    let vw_height = num_weights.div_ceil(image_data.width()); // 4x u8 -> 1x pixel
    println!(" · Weights: {}", num_weights.to_string().cyan().bold());

    let ibms = glb.nodes()
        .filter_map(|node| node.skin())
        .filter_map(|skin| skin
            .reader(|buffer| Some(&buffers[buffer.index()]))
            .read_inverse_bind_matrices())
        .flatten()
        .map(|mat| Mat4::from_cols_array_2d(&mat))
        .collect::<Vec<_>>();

    let num_ibms = ibms.len() as u32;
    let ibm_height = (num_ibms * 12).div_ceil(image_data.width()); // 12x f32 (only first three rows) -> 12x pixels
    println!(" · Inverse Bind Matrices: {}", num_ibms.to_string().cyan().bold());

    let extra = glb.nodes()
        .map(|node| node.extras())
        .find_map(|extras| extras.iter().find_map(|extra| {
            serde_json::from_str::<GltfMcExtra>(extra.get()).ok()
        }))
        .expect("No gltf-mc relevant extra information found in .glb file.");
    println!(" · Extra: \n{}", extra);

    let output_height: u32 = 1  // Marker row
        + uv_height             // UV-Mapping (required by core shaders)
        + image_data.height()   // Model texture
        + vi_height             // Vertex indices
        + vp_height             // Vertex positions
        + vt_height             // UV coordinates
        + vn_height             // Vertex normals
        + vj_height             // Vertex joints
        + vw_height             // Vertex weights
        + ibm_height;           // Inverse bind matrices

    if output_height > 4096 && image_data.width() < 4096 || output_height > 8 * image_data.width() {
        println!("output height ({}) may be too high, consider increasing width of input texture (currently {})", output_height, image_data.width());
    }

    // create output image
    let mut output_image = image::DynamicImage::new_rgba8(
        image_data.width(), output_height);

    // marker
    output_image.put_pixel(0, 0, image::Rgba([
        12, 34, 56, extra.gltfmc_marker]));

    // texture size
    output_image.put_pixel(1, 0, image::Rgba([
        (image_data.width() >> 8) as u8,
        (image_data.width() & 0xFF) as u8,
        (image_data.height() >> 8) as u8,
        (image_data.height() & 0xFF) as u8]));

    // data heights
    output_image.put_pixel(2, 0, image::Rgba([
        ((uv_height >> 8) & 0xFF) as u8,
        (uv_height & 0xFF) as u8,
        ((vi_height >> 8) & 0xFF) as u8,
        (vi_height & 0xFF) as u8]));
    output_image.put_pixel(3, 0, image::Rgba([
        ((vp_height >> 8) & 0xFF) as u8,
        (vp_height & 0xFF) as u8,
        ((vt_height >> 8) & 0xFF) as u8,
        (vt_height & 0xFF) as u8]));
    output_image.put_pixel(4, 0, image::Rgba([
        ((vn_height >> 8) & 0xFF) as u8,
        (vn_height & 0xFF) as u8,
        ((vj_height >> 8) & 0xFF) as u8,
        (vj_height & 0xFF) as u8]));
    output_image.put_pixel(5, 0, image::Rgba([
        ((vw_height >> 8) & 0xFF) as u8,
        (vw_height & 0xFF) as u8,
        ((ibm_height >> 8) & 0xFF) as u8,
        (ibm_height & 0xFF) as u8]));

    // texture
    output_image.copy_from(&image_data, 0, 1 + uv_height)
        .expect("Failed to copy texture to output image");

    let mut y_offset = 1 + uv_height + image_data.height();

    // vertex indices
    for (i, &value) in indices.iter().enumerate() {
        write_int(&mut output_image, i as u32, y_offset, image_data.width(), value);
    }
    y_offset += vi_height;

    // vertex positions
    for (i, &value) in positions.iter().flatten().enumerate() {
        let encoded = POW_2_23 + value * POW_2_16;
        write_float(&mut output_image, i as u32, y_offset, image_data.width(), encoded);
    }
    y_offset += vp_height;

    // uv coordinates
    for (i, &value) in uvs.iter().flatten().enumerate() {
        let encoded = value * POW_2_16;
        write_float(&mut output_image, i as u32, y_offset, image_data.width(), encoded);
    }
    y_offset += vt_height;

    // vertex normals
    for (i, &value) in normals.iter().flatten().enumerate() {
        let encoded = POW_2_23 + value * POW_2_16;
        write_float(&mut output_image, i as u32, y_offset, image_data.width(), encoded);
    }
    y_offset += vn_height;

    // vertex joints
    for (i, &value) in joints.iter().enumerate() {
        write_pixel(&mut output_image, i as u32, y_offset, image_data.width(), value);
    }
    y_offset += vj_height;

    // vertex weights
    for (i, &value) in weights.iter().enumerate() {
        write_pixel(&mut output_image, i as u32, y_offset, image_data.width(), value);
    }
    y_offset += vw_height;

    // inverse bind matrices
    for (i, value) in ibms.iter().enumerate() {
        write_mat4(&mut output_image, i as u32, y_offset, image_data.width(), value);
    }
    y_offset += ibm_height;

    if num_animations > 0 {
        let skin = glb.skins().next()
            .expect("No skin found in model, but required for animation extraction.");

        glb.animations().par_bridge().for_each(|animation| {
            let animation_name = animation.name().unwrap_or("unnamed").to_snake_case();

            let output_texture_path = output_texture_path.join(&animation_name);
            let output_model_path = output_model_path.join(&animation_name);

            let result = extract_skinning_matrices(&animation, &skin, &buffers);

            let animation_height = (result.num_frames * result.num_bones * 12).div_ceil(image_data.width());

            let animated_output_height = output_height + animation_height;

            let mut output_image_2 = image::DynamicImage::new_rgba8(
                image_data.width(), animated_output_height);
            output_image_2.copy_from(&output_image, 0, 0)
                .expect("Failed to copy output image to new image for animation data.");
            let mut output_image = &mut output_image_2;

            output_image.put_pixel(6, 0, image::Rgba([
                ((result.num_frames >> 8) & 0xFF) as u8,
                (result.num_frames & 0xFF) as u8,
                (result.num_bones >> 8) as u8,
                (result.num_bones & 0xFF) as u8]));

            for (frame_index, frame) in result.matrices.iter().enumerate() {
                for (matrix_index, matrix) in frame.iter().enumerate() {
                    write_mat4(&mut output_image, frame_index as u32 * result.num_bones + matrix_index as u32, y_offset, image_data.width(), matrix)
                }
            }

            let texture_namespace = args.texture_namespace.clone()
                .map(|tex_ns| format!("{tex_ns}/{animation_name}"));

            let model_definition = generate_model_definition(
                &texture_namespace,
                &output_texture_path,
                &mut output_image,
                num_faces,
                image_data.width(),
                animated_output_height);

            save_output_texture(&output_texture_path, &mut output_image);

            save_model_definition(&output_model_path, &model_definition);
        });
    }
    else {
        // no animations
        output_image.put_pixel(6, 0, image::Rgba([0, 0, 0, 255]));

        let model_definition = generate_model_definition(
            &args.texture_namespace,
            &output_texture_path,
            &mut output_image,
            num_faces,
            image_data.width(),
            output_height);

        save_output_texture(&output_texture_path, &mut output_image);

        save_model_definition(&output_model_path, &model_definition);
    }
}

fn save_output_texture(path: &Path, output_image: &mut image::DynamicImage) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .expect("Failed to create output texture directory");
    }
    output_image.save(path.with_extension("png"))
        .expect("Failed to save output image");
}

fn save_model_definition(path: &Path, model_definition: &serde_json::Value) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .expect("Failed to create output model directory");
    }
    std::fs::write(path.with_extension("json"), serde_json::to_string(model_definition).unwrap())
        .expect("Failed to save model definition");
}

#[inline]
fn write_int(image: &mut image::DynamicImage, index: u32, offset: u32, texture_width: u32, value: u32) {
    let x = index % texture_width;
    let y = offset + index / texture_width;

    image.put_pixel(x, y, image::Rgba([
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
        255]));
}

#[inline]
fn write_float(image: &mut image::DynamicImage, index: u32, offset: u32, texture_width: u32, value: f32) {
    let x = index % texture_width;
    let y = offset + index / texture_width;

    image.put_pixel(x, y, image::Rgba([
        ((value / 65536.0) % 256.0) as u8,
        ((value / 256.0) % 256.0) as u8,
        (value % 256.0) as u8,
        255]));
}

#[inline]
fn write_pixel(image: &mut image::DynamicImage, index: u32, offset: u32, texture_width: u32, value: [u8; 4]) {
    let x = index % texture_width;
    let y = offset + index / texture_width;

    image.put_pixel(x, y, image::Rgba(value));
}

#[inline]
fn write_mat4(image: &mut image::DynamicImage, index: u32, offset: u32, texture_width: u32, value: &Mat4) {
    for (i, &value) in value.to_rows_array().iter().take(12).enumerate() {
        write_float(image, index * 12 + i as u32, offset, texture_width, POW_2_23 + POW_2_16 * value);
    }
}

fn generate_model_definition(
    texture_namespace: &Option<String>,
    output_texture_path: &Path,
    output_image: &mut image::DynamicImage,
    num_triangles: u32,
    texture_width: u32,
    output_height: u32,
) -> serde_json::Value {
    // use the provided texture namespace or convert the output texture
    // path to model definition format. If the format is not recognized,
    // use the file name as is.
    let texture_path = match texture_namespace {
        Some(ns) => ns,
        None => &output_texture_path
            .strip_prefix("../assets/")
            .ok()
            .and_then(|path| {
                let mut parts = path.components();
                let namespace = parts.next()?;
                let folder = parts.next()?;
                let rest = parts.next()?;

                if let Component::Normal(folder_str) = folder && folder_str != "textures" {
                    return None;
                }

                Some(format!("{}:{}", namespace.as_os_str().to_str()?, rest.as_os_str().to_str()?))
            })
            .unwrap_or(output_texture_path
                .to_str()
                .unwrap()
                .to_string())
    };

    // base model definition
    let mut model_definition = serde_json::json!({
        "textures": {"0": texture_path},
        "elements": [],
        "display": {
            "thirdperson_righthand": {"rotation": [85, 0, 0]},
            "thirdperson_lefthand": {"rotation": [85, 0, 0]},
        }
    });

    let elements = model_definition
        .as_object_mut().unwrap()
        .get_mut("elements").unwrap()
        .as_array_mut().unwrap();

    // for each triangle, add an element to the model definition with the corresponding UV coordinates
    for i in 0..num_triangles {
        let [x, y] = store_uv_offset(output_image, i, texture_width);

        elements.push(serde_json::json!({
            "from": [8, 0, 8],
            "to": [24, 16, 8],
            "faces": {
                "north": {
                    // used for calculating the top-left pixel
                    "uv": [
                        (x as f32 + 0.1) * 16.0 / texture_width as f32,
                        (y as f32 + 0.1) * 16.0 / output_height as f32,
                        (x as f32 + 0.9) * 16.0 / texture_width as f32,
                        (y as f32 + 0.9) * 16.0 / output_height as f32,
                    ],
                    "texture": "#0",
                    "tintindex": 0,
                }
            },
        }));
    }

    model_definition
}

fn store_uv_offset(image: &mut image::DynamicImage, index: u32, texture_width: u32) -> [u32; 2] {
    let x = index % texture_width;
    let y = 1 + index / texture_width;

    image.put_pixel(x, y, image::Rgba([
        ((x >> 8) & 0xFF) as u8,
        (x & 0xFF) as u8,
        ((y >> 8) & 0xFF) as u8,
        (y & 0xFF) as u8]));
    [x, y]
}

struct BoneTrack {
    translations: Vec<Vec3>,
    rotations: Vec<Quat>,
    scales: Vec<Vec3>,
}

struct SkinningMatrices {
    matrices: Vec<Vec<Mat4>>,
    num_frames: u32,
    num_bones: u32,
}

fn extract_skinning_matrices(animation: &Animation, skin: &Skin, buffers: &Vec<gltf::buffer::Data>) -> SkinningMatrices {

    // read IBMs (B_i^-1)
    let reader = skin.reader(|buffer| Some(&buffers[buffer.index()]));
    let inv_bind_matrices: Vec<Mat4> = reader
        .read_inverse_bind_matrices()
        .expect("Missing IBMs")
        .map(|m| Mat4::from_cols_array_2d(&m))
        .collect();

    // map joint node indices to skin joint index (0..num_bones)
    let joints: Vec<gltf::Node> = skin.joints().collect();
    let num_bones = joints.len();
    let node_to_joint_idx: HashMap<usize, usize> = joints
        .iter()
        .enumerate()
        .map(|(joint_idx, node)| (node.index(), joint_idx))
        .collect();

    // build parent hierarchy inside the skeleton
    let mut parent_indices = vec![None; num_bones];
    for (joint_idx, node) in joints.iter().enumerate() {
        for child in node.children() {
            if let Some(&child_joint_idx) = node_to_joint_idx.get(&child.index()) {
                parent_indices[child_joint_idx] = Some(joint_idx);
            }
        }
    }

    // read raw animation channels into per-bone tracks
    let mut tracks: HashMap<usize, BoneTrack> = HashMap::new();
    let mut total_frames = 0;

    for channel in animation.channels() {
        let target_node = channel.target().node().index();
        let Some(&joint_idx) = node_to_joint_idx.get(&target_node) else {
            continue; // ignore non-bone animations
        };

        let track = tracks.entry(joint_idx).or_insert_with(|| BoneTrack {
            translations: Vec::new(),
            rotations: Vec::new(),
            scales: Vec::new(),
        });

        let anim_reader = channel.reader(|buffer| Some(&buffers[buffer.index()]));
        if let Some(outputs) = anim_reader.read_outputs() {
            match outputs {
                ReadOutputs::Translations(iter) => {
                    track.translations = iter.map(Vec3::from_array).collect();
                    total_frames = total_frames.max(track.translations.len());
                }
                ReadOutputs::Rotations(rotations) => {
                    track.rotations = rotations.into_f32().map(Quat::from_array).collect();
                    total_frames = total_frames.max(track.rotations.len());
                }
                ReadOutputs::Scales(iter) => {
                    track.scales = iter.map(Vec3::from_array).collect();
                    total_frames = total_frames.max(track.scales.len());
                }
                ReadOutputs::MorphTargetWeights(_) => {}
            }
        }
    }

    // compute final skinning matrices for each frame
    let mut all_frames_matrices: Vec<Vec<Mat4>> = Vec::with_capacity(total_frames);

    for frame in 0..total_frames {
        // build local matrix for each bone at this frame
        let mut local_matrices = vec![Mat4::IDENTITY; num_bones];
        for (joint_idx, node) in joints.iter().enumerate() {
            let (default_t, default_r, default_s) = node.transform().decomposed();
            let mut t = Vec3::from_array(default_t);
            let mut r = Quat::from_xyzw(default_r[0], default_r[1], default_r[2], default_r[3]);
            let mut s = Vec3::from_array(default_s);

            if let Some(track) = tracks.get(&joint_idx) {
                if let Some(&anim_t) = track.translations.get(frame) { t = anim_t; }
                if let Some(&anim_r) = track.rotations.get(frame) { r = anim_r; }
                if let Some(&anim_s) = track.scales.get(frame) { s = anim_s; }
            }

            local_matrices[joint_idx] = Mat4::from_scale_rotation_translation(s, r, t);
        }

        // resolve hierarchy (global matrix M_i(t))
        fn compute_global(
            idx: usize,
            locals: &[Mat4],
            parents: &[Option<usize>],
            cache: &mut [Option<Mat4>],
        ) -> Mat4 {
            if let Some(cached) = cache[idx] {
                return cached;
            }
            let global = match parents[idx] {
                Some(parent_idx) => compute_global(parent_idx, locals, parents, cache) * locals[idx],
                None => locals[idx],
            };
            cache[idx] = Some(global);
            global
        }

        let mut global_cache = vec![None; num_bones];
        let mut frame_skin_matrices = Vec::with_capacity(num_bones);

        // multiply global animated matrix * inverse bind matrix
        for joint_idx in 0..num_bones {
            let global_m = compute_global(joint_idx, &local_matrices, &parent_indices, &mut global_cache);
            let final_skin_matrix = global_m * inv_bind_matrices[joint_idx];
            frame_skin_matrices.push(final_skin_matrix);
        }

        all_frames_matrices.push(frame_skin_matrices);
    }

    SkinningMatrices {
        matrices: all_frames_matrices,
        num_frames: total_frames as u32,
        num_bones: num_bones as u32,
    }
}
