//! Pure Rust offline SVG QR Code generator (Byte mode, Error Correction L, Versions 1..=6).
//! Zero external network APIs — used for Share URL & Local Desktop↔Android Sync.

struct VersionSpec {
    size: usize,
    data_codewords: usize,
    ec_codewords: usize,
    alignments: &'static [usize],
}

const VERSIONS: &[VersionSpec] = &[
    VersionSpec { size: 21, data_codewords: 19, ec_codewords: 7, alignments: &[] },
    VersionSpec { size: 25, data_codewords: 34, ec_codewords: 10, alignments: &[6, 18] },
    VersionSpec { size: 29, data_codewords: 55, ec_codewords: 15, alignments: &[6, 22] },
    VersionSpec { size: 33, data_codewords: 80, ec_codewords: 20, alignments: &[6, 26] },
    VersionSpec { size: 37, data_codewords: 108, ec_codewords: 26, alignments: &[6, 30] },
];

pub fn encode_qr_svg(text: &str, fg: &str, bg: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let spec = VERSIONS
        .iter()
        .find(|v| bytes.len() + 2 <= v.data_codewords)
        .ok_or_else(|| "Teks terlalu panjang untuk QR offline (maks 106 byte).".to_string())?;

    let mut bits = Vec::with_capacity(spec.data_codewords * 8);
    push_bits(&mut bits, 0b0100, 4); // Byte mode
    push_bits(&mut bits, bytes.len() as u32, 8);
    for &b in bytes {
        push_bits(&mut bits, b as u32, 8);
    }
    let max_bits = spec.data_codewords * 8;
    let term = 4.min(max_bits - bits.len());
    push_bits(&mut bits, 0, term);
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }

    let mut codewords = Vec::with_capacity(spec.data_codewords + spec.ec_codewords);
    for chunk in bits.chunks(8) {
        let mut val = 0u8;
        for &bit in chunk {
            val = (val << 1) | u8::from(bit);
        }
        codewords.push(val);
    }
    let mut pad_toggle = false;
    while codewords.len() < spec.data_codewords {
        codewords.push(if pad_toggle { 0x11 } else { 0xEC });
        pad_toggle = !pad_toggle;
    }

    let ec = rs_compute_ec(&codewords, spec.ec_codewords);
    codewords.extend_from_slice(&ec);

    let n = spec.size;
    let mut modules = vec![vec![false; n]; n];
    let mut reserved = vec![vec![false; n]; n];

    place_finder(&mut modules, &mut reserved, 0, 0);
    place_finder(&mut modules, &mut reserved, n - 7, 0);
    place_finder(&mut modules, &mut reserved, 0, n - 7);

    // Timing patterns
    for i in 8..n - 8 {
        let dark = i % 2 == 0;
        modules[6][i] = dark;
        modules[i][6] = dark;
        reserved[6][i] = true;
        reserved[i][6] = true;
    }

    // Alignment patterns (skip corners occupied by finders)
    for &ay in spec.alignments {
        for &ax in spec.alignments {
            if (ax == 6 && ay == 6) || (ax == 6 && ay == n - 7) || (ax == n - 7 && ay == 6) {
                continue;
            }
            for dy in -2isize..=2 {
                for dx in -2isize..=2 {
                    let x = (ax as isize + dx) as usize;
                    let y = (ay as isize + dy) as usize;
                    let dark = dx.abs() == 2 || dy.abs() == 2 || (dx == 0 && dy == 0);
                    modules[y][x] = dark;
                    reserved[y][x] = true;
                }
            }
        }
    }

    // Dark module & reserve format info areas
    modules[n - 8][8] = true;
    reserved[n - 8][8] = true;
    for i in 0..9 {
        if i != 6 {
            reserved[8][i] = true;
            reserved[i][8] = true;
        }
    }
    for i in 0..8 {
        reserved[8][n - 1 - i] = true;
        reserved[n - 1 - i][8] = true;
    }

    // Place data bits in zig-zag order + mask 0 ((row + col) % 2 == 0)
    let mut bit_idx = 0usize;
    let total_bits = codewords.len() * 8;
    let mut col = n as isize - 1;
    let mut upward = true;
    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        let rows: Vec<usize> = if upward {
            (0..n).rev().collect()
        } else {
            (0..n).collect()
        };
        for r in rows {
            for offset in 0..2 {
                let c = (col - offset) as usize;
                if reserved[r][c] {
                    continue;
                }
                let bit = if bit_idx < total_bits {
                    let byte = codewords[bit_idx / 8];
                    let shift = 7 - (bit_idx % 8);
                    bit_idx += 1;
                    ((byte >> shift) & 1) == 1
                } else {
                    false
                };
                modules[r][c] = if (r + c).is_multiple_of(2) { !bit } else { bit };
            }
        }
        upward = !upward;
        col -= 2;
    }

    // Format info for ECC L (01) + Mask 0 (000) -> masked BCH = 0x77C4
    let format_bits: u16 = 0x77C4;
    for i in 0..15 {
        let dark = ((format_bits >> i) & 1) == 1;
        if i < 6 {
            modules[8][i] = dark;
        } else if i < 8 {
            modules[8][i + 1] = dark;
        } else {
            modules[14 - i][8] = dark;
        }

        if i < 8 {
            modules[n - 1 - i][8] = dark;
        } else {
            modules[8][n - 15 + i] = dark;
        }
    }

    let quiet = 4usize;
    let view = n + quiet * 2;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {view} {view}\" shape-rendering=\"crispEdges\"><rect width=\"{view}\" height=\"{view}\" fill=\"{bg}\"/><path fill=\"{fg}\" d=\""
    );
    for (r, row) in modules.iter().enumerate() {
        for (c, &dark) in row.iter().enumerate() {
            if dark {
                svg.push_str(&format!("M{} {}h1v1h-1z", c + quiet, r + quiet));
            }
        }
    }
    svg.push_str("\"/></svg>");
    Ok(svg)
}

fn push_bits(out: &mut Vec<bool>, val: u32, count: usize) {
    for i in (0..count).rev() {
        out.push(((val >> i) & 1) == 1);
    }
}

fn place_finder(modules: &mut [Vec<bool>], reserved: &mut [Vec<bool>], ox: usize, oy: usize) {
    let n = modules.len() as isize;
    for dy in -1isize..=7 {
        for dx in -1isize..=7 {
            let x = ox as isize + dx;
            let y = oy as isize + dy;
            if x < 0 || y < 0 || x >= n || y >= n {
                continue;
            }
            let in_box = (0..=6).contains(&dx) && (0..=6).contains(&dy);
            let dark = in_box
                && (dx == 0
                    || dx == 6
                    || dy == 0
                    || dy == 6
                    || ((2..=4).contains(&dx) && (2..=4).contains(&dy)));
            modules[y as usize][x as usize] = dark;
            reserved[y as usize][x as usize] = true;
        }
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1d;
        }
        b >>= 1;
    }
    res
}

fn rs_generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; poly.len() + 1];
        for (i, &c) in poly.iter().enumerate() {
            next[i] ^= c;
            next[i + 1] ^= gf_mul(c, root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn rs_compute_ec(data: &[u8], ec_len: usize) -> Vec<u8> {
    let poly = rs_generator(ec_len);
    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.remove(0);
        rem.push(0);
        for (r, &g) in rem.iter_mut().zip(poly[1..].iter()) {
            *r ^= gf_mul(g, factor);
        }
    }
    rem
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_offline_svg_qr_for_url() {
        let svg = encode_qr_svg("https://github.com/rust-lang", "#ffffff", "#141518").unwrap();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("</svg>"));
        assert!(svg.contains("h1v1h-1z"));
    }

    #[test]
    fn rejects_payload_beyond_capacity() {
        let long = "a".repeat(200);
        assert!(encode_qr_svg(&long, "#000", "#fff").is_err());
    }
}
