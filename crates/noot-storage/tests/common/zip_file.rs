//! A zip file that is made here, for tests. Tests in other crates take this file in by its
//! path.
#![allow(dead_code)]

use std::io::Write;

/// A zip file of some files. Every second file is packed and the others are stored as they
/// are. The names are the bytes that are given, and the file does not say how they are written.
pub fn zip(files: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (n, (name, bytes)) in files.iter().enumerate() {
        let (method, packed) = match n % 2 {
            0 => (0u16, bytes.clone()),
            _ => {
                let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                packer.write_all(bytes).unwrap();
                (8, packer.finish().unwrap())
            }
        };
        let header = out.len() as u32;
        // What the header of a file and its line in the list at the end share.
        let about = |to: &mut Vec<u8>| {
            to.extend(20u16.to_le_bytes());
            to.extend(0u16.to_le_bytes());
            to.extend(method.to_le_bytes());
            to.extend([0; 8]);
            to.extend((packed.len() as u32).to_le_bytes());
            to.extend((bytes.len() as u32).to_le_bytes());
            to.extend((name.len() as u16).to_le_bytes());
            to.extend(0u16.to_le_bytes());
        };
        out.extend([0x50, 0x4B, 3, 4]);
        about(&mut out);
        out.extend(name);
        out.extend(&packed);
        list.extend([0x50, 0x4B, 1, 2]);
        list.extend(20u16.to_le_bytes());
        about(&mut list);
        list.extend([0; 10]);
        list.extend(header.to_le_bytes());
        list.extend(name);
    }
    let (count, from) = (files.len() as u16, out.len() as u32);
    out.extend(&list);
    out.extend([0x50, 0x4B, 5, 6, 0, 0, 0, 0]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(from.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}
