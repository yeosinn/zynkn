//! Pure-Rust ISO/IEC 18004 QR Code encoder (Byte mode, EC Level L, Versions 1–6).
//! Zero external dependencies, 100% offline. Produces both a boolean module matrix
//! (for razor-sharp GPU rendering) and a standalone SVG string for export.

struct VersionSpec {
    version: u8,
    size: usize,
    data_cw: usize,
    ec_cw_per_block: usize,
    max_bytes: usize,
    align: &'static [usize],
}

/// Error correction level L capacities in bytes for Versions 1..=6 (Byte mode).
const VERSIONS: &[VersionSpec] = &[
    VersionSpec { version: 1, size: 21, data_cw: 19, ec_cw_per_block: 7, max_bytes: 17, align: &[] },
    VersionSpec { version: 2, size: 25, data_cw: 34, ec_cw_per_block: 10, max_bytes: 32, align: &[6, 18] },
    VersionSpec { version: 3, size: 29, data_cw: 55, ec_cw_per_block: 15, max_bytes: 53, align: &[6, 22] },
    VersionSpec { version: 4, size: 33, data_cw: 80, ec_cw_per_block: 20, max_bytes: 78, align: &[6, 26] },
    VersionSpec { version: 5, size: 37, data_cw: 108, ec_cw_per_block: 26, max_bytes: 106, align: &[6, 30] },
    VersionSpec { version: 6, size: 41, data_cw: 136, ec_cw_per_block: 18, max_bytes: 134, align: &[6, 34] }, // 2 blocks of 68 data + 18 EC
];

/// Encoded QR code matrix (`modules[row * size + col] == true` means dark module).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrCode {
    pub version: u8,
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrCode {
    /// Encodes up to 134 UTF-8 bytes into an EC-L QR code matrix.
    pub fn encode_bytes(data: &[u8]) -> Option<Self> {
        let spec = VERSIONS.iter().find(|v| data.len() <= v.max_bytes)?;
        let (version, size, data_cw, ec_cw_per_block, align) = (
            spec.version,
            spec.size,
            spec.data_cw,
            spec.ec_cw_per_block,
            spec.align,
        );

        let blocks: usize = if version == 6 { 2 } else { 1 };
        let cw_per_block = data_cw / blocks;

        // 1. Build bit stream: Byte mode (0100) + 8-bit length + payload + terminator + padding
        let mut bits = Vec::with_capacity(data_cw * 8);
        push_bits(&mut bits, 0b0100, 4);
        push_bits(&mut bits, data.len() as u32, 8);
        for &b in data {
            push_bits(&mut bits, b as u32, 8);
        }
        let max_bits = data_cw * 8;
        let term = (max_bits - bits.len()).min(4);
        push_bits(&mut bits, 0, term);
        while !bits.len().is_multiple_of(8) {
            bits.push(false);
        }
        let mut codewords = Vec::with_capacity(data_cw);
        for chunk in bits.chunks(8) {
            let mut v = 0u8;
            for &bit in chunk {
                v = (v << 1) | u8::from(bit);
            }
            codewords.push(v);
        }
        const PAD: [u8; 2] = [0xEC, 0x11];
        let mut p_idx = 0usize;
        while codewords.len() < data_cw {
            codewords.push(PAD[p_idx % 2]);
            p_idx += 1;
        }

        // 2. Reed-Solomon error correction per block + interleaving
        let mut data_blocks: Vec<Vec<u8>> = Vec::with_capacity(blocks);
        let mut ec_blocks: Vec<Vec<u8>> = Vec::with_capacity(blocks);
        for bi in 0..blocks {
            let blk = codewords[bi * cw_per_block..(bi + 1) * cw_per_block].to_vec();
            let ec = rs_encode(&blk, ec_cw_per_block);
            data_blocks.push(blk);
            ec_blocks.push(ec);
        }
        let mut stream = Vec::with_capacity(data_cw + ec_cw_per_block * blocks);
        for i in 0..cw_per_block {
            for blk in &data_blocks {
                stream.push(blk[i]);
            }
        }
        for i in 0..ec_cw_per_block {
            for ec in &ec_blocks {
                stream.push(ec[i]);
            }
        }

        // 3. Function patterns + reserved mask
        let mut base = vec![false; size * size];
        let mut is_func = vec![false; size * size];
        draw_finder(&mut base, &mut is_func, size, 0, 0);
        draw_finder(&mut base, &mut is_func, size, size - 7, 0);
        draw_finder(&mut base, &mut is_func, size, 0, size - 7);
        for &r in align {
            for &c in align {
                if (r == 6 && c == 6)
                    || (r == 6 && c == size - 7)
                    || (r == size - 7 && c == 6)
                {
                    continue;
                }
                draw_alignment(&mut base, &mut is_func, size, r, c);
            }
        }
        for i in 8..(size - 8) {
            let dark = i % 2 == 0;
            set_func(&mut base, &mut is_func, size, 6, i, dark);
            set_func(&mut base, &mut is_func, size, i, 6, dark);
        }
        // Dark module
        set_func(&mut base, &mut is_func, size, 4 * version as usize + 9, 8, true);
        // Reserve format info areas
        reserve_format_bits(&mut is_func, size);

        // 4. Zigzag data placement
        let mut bit_idx = 0usize;
        let total_bits = stream.len() * 8;
        let mut col = size as isize - 1;
        let mut upward = true;
        while col > 0 {
            if col == 6 {
                col -= 1;
            }
            for step in 0..size {
                let row = if upward { size - 1 - step } else { step };
                for dx in 0..2 {
                    let c = (col - dx) as usize;
                    let idx = row * size + c;
                    if is_func[idx] {
                        continue;
                    }
                    let bit = if bit_idx < total_bits {
                        let byte = stream[bit_idx / 8];
                        ((byte >> (7 - (bit_idx % 8))) & 1) == 1
                    } else {
                        false
                    };
                    bit_idx += 1;
                    base[idx] = bit;
                }
            }
            col -= 2;
            upward = !upward;
        }

        // 5. Evaluate all 8 masks and choose lowest penalty
        let mut best_modules = Vec::new();
        let mut best_score = u32::MAX;
        for mask in 0u8..8 {
            let mut m = base.clone();
            for r in 0..size {
                for c in 0..size {
                    let idx = r * size + c;
                    if !is_func[idx] && mask_bit(mask, r, c) {
                        m[idx] = !m[idx];
                    }
                }
            }
            write_format_bits(&mut m, size, mask);
            let score = penalty_score(&m, size);
            if score < best_score {
                best_score = score;
                best_modules = m;
            }
        }

        Some(Self {
            version,
            size,
            modules: best_modules,
        })
    }

    pub fn is_dark(&self, row: usize, col: usize) -> bool {
        self.modules[row * self.size + col]
    }

    /// Renders a clean, self-contained SVG with a 4-module quiet zone.
    pub fn to_svg(&self, fg_hex: &str, bg_hex: &str) -> String {
        let quiet = 4usize;
        let full = self.size + quiet * 2;
        let mut path = String::with_capacity(self.size * self.size * 6);
        for r in 0..self.size {
            for c in 0..self.size {
                if self.is_dark(r, c) {
                    use std::fmt::Write;
                    let _ = write!(&mut path, "M{},{}h1v1h-1z", c + quiet, r + quiet);
                }
            }
        }
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {full} {full}" shape-rendering="crispEdges"><rect width="{full}" height="{full}" fill="{bg_hex}"/><path d="{path}" fill="{fg_hex}"/></svg>"##
        )
    }
}

fn push_bits(out: &mut Vec<bool>, val: u32, count: usize) {
    for i in (0..count).rev() {
        out.push(((val >> i) & 1) == 1);
    }
}

fn set_func(grid: &mut [bool], is_func: &mut [bool], size: usize, r: usize, c: usize, dark: bool) {
    let idx = r * size + c;
    grid[idx] = dark;
    is_func[idx] = true;
}

fn draw_finder(grid: &mut [bool], is_func: &mut [bool], size: usize, r0: usize, c0: usize) {
    for dr in -1isize..=7 {
        for dc in -1isize..=7 {
            let r = r0 as isize + dr;
            let c = c0 as isize + dc;
            if r < 0 || c < 0 || r >= size as isize || c >= size as isize {
                continue;
            }
            let dark = (0..=6).contains(&dr)
                && (0..=6).contains(&dc)
                && (dr == 0
                    || dr == 6
                    || dc == 0
                    || dc == 6
                    || ((2..=4).contains(&dr) && (2..=4).contains(&dc)));
            set_func(grid, is_func, size, r as usize, c as usize, dark);
        }
    }
}

fn draw_alignment(grid: &mut [bool], is_func: &mut [bool], size: usize, cr: usize, cc: usize) {
    for dr in -2isize..=2 {
        for dc in -2isize..=2 {
            let r = (cr as isize + dr) as usize;
            let c = (cc as isize + dc) as usize;
            let dark = dr.abs().max(dc.abs()) != 1;
            set_func(grid, is_func, size, r, c, dark);
        }
    }
}

fn reserve_format_bits(is_func: &mut [bool], size: usize) {
    for i in 0..9 {
        if i != 6 {
            is_func[8 * size + i] = true;
            is_func[i * size + 8] = true;
        }
    }
    for i in 0..8 {
        is_func[8 * size + (size - 1 - i)] = true;
    }
    for i in 0..7 {
        is_func[(size - 1 - i) * size + 8] = true;
    }
}

fn write_format_bits(grid: &mut [bool], size: usize, mask: u8) {
    // EC level L = 01
    let data = (0b01u16 << 3) | (mask as u16);
    let mut rem = data << 10;
    for i in (0..5).rev() {
        if (rem >> (i + 10)) & 1 == 1 {
            rem ^= 0b101_0011_0111 << i;
        }
    }
    let bits = ((data << 10) | rem) ^ 0b101_0100_0001_0010;
    let bit_at = |i: usize| ((bits >> i) & 1) == 1;

    // Top-left copy (MSB = bit 14)
    for i in 0..6 {
        grid[8 * size + i] = bit_at(14 - i);
    }
    grid[8 * size + 7] = bit_at(8);
    grid[8 * size + 8] = bit_at(7);
    grid[7 * size + 8] = bit_at(6);
    for i in 0..6 {
        grid[(5 - i) * size + 8] = bit_at(5 - i);
    }

    // Bottom-left & top-right copy
    for i in 0..7 {
        grid[(size - 1 - i) * size + 8] = bit_at(14 - i);
    }
    for i in 0..8 {
        grid[8 * size + (size - 8 + i)] = bit_at(7 - i);
    }
}

fn mask_bit(mask: u8, r: usize, c: usize) -> bool {
    match mask {
        0 => (r + c).is_multiple_of(2),
        1 => r.is_multiple_of(2),
        2 => c.is_multiple_of(3),
        3 => (r + c).is_multiple_of(3),
        4 => (r / 2 + c / 3).is_multiple_of(2),
        5 => ((r * c) % 2) + ((r * c) % 3) == 0,
        6 => (((r * c) % 2) + ((r * c) % 3)).is_multiple_of(2),
        _ => (((r + c) % 2) + ((r * c) % 3)).is_multiple_of(2),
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
            a ^= 0x1D; // primitive polynomial x^8+x^4+x^3+x^2+1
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
        for (i, &coef) in poly.iter().enumerate() {
            next[i] ^= coef;
            next[i + 1] ^= gf_mul(coef, root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn rs_encode(data: &[u8], ec_len: usize) -> Vec<u8> {
    let gen_poly = rs_generator(ec_len);
    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.rotate_left(1);
        rem[ec_len - 1] = 0;
        for i in 0..ec_len {
            rem[i] ^= gf_mul(gen_poly[i + 1], factor);
        }
    }
    rem
}

fn penalty_score(grid: &[bool], size: usize) -> u32 {
    let mut score = 0u32;
    // Run-length rule
    for r in 0..size {
        let mut run = 1u32;
        for c in 1..size {
            if grid[r * size + c] == grid[r * size + c - 1] {
                run += 1;
            } else {
                if run >= 5 {
                    score += 3 + (run - 5);
                }
                run = 1;
            }
        }
        if run >= 5 {
            score += 3 + (run - 5);
        }
    }
    for c in 0..size {
        let mut run = 1u32;
        for r in 1..size {
            if grid[r * size + c] == grid[(r - 1) * size + c] {
                run += 1;
            } else {
                if run >= 5 {
                    score += 3 + (run - 5);
                }
                run = 1;
            }
        }
        if run >= 5 {
            score += 3 + (run - 5);
        }
    }
    // 2x2 blocks
    for r in 0..(size - 1) {
        for c in 0..(size - 1) {
            let v = grid[r * size + c];
            if grid[r * size + c + 1] == v
                && grid[(r + 1) * size + c] == v
                && grid[(r + 1) * size + c + 1] == v
            {
                score += 3;
            }
        }
    }
    // Dark ratio balance
    let dark = grid.iter().filter(|&&b| b).count() as i32;
    let total = (size * size) as i32;
    let pct = (dark * 100) / total;
    score += ((pct - 50).unsigned_abs() / 5) * 10;
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_urls_and_emits_valid_svg() {
        let qr = QrCode::encode_bytes(b"https://n.zynkapp.es/").expect("v2 QR");
        assert_eq!(qr.version, 2);
        assert_eq!(qr.size, 25);
        // Top-left finder corners dark, inner ring light
        assert!(qr.is_dark(0, 0));
        assert!(qr.is_dark(0, 6));
        assert!(!qr.is_dark(1, 1));
        assert!(qr.is_dark(3, 3));
        // Dark module at (4*version + 9, 8)
        assert!(qr.is_dark(4 * qr.version as usize + 9, 8));
        let svg = qr.to_svg("#0E0F12", "#FFFFFF");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("viewBox=\"0 0 33 33\""));
        assert!(svg.ends_with("</svg>"));
    }

    #[test]
    fn rejects_payload_over_v6_capacity() {
        let big = vec![b'a'; 140];
        assert!(QrCode::encode_bytes(&big).is_none());
    }

    #[test]
    fn supports_version_6_two_block_interleaving() {
        let url = "https://github.com/yeosinn/zynkn/releases/tag/v0.8.0-flagship-preview-super-long-path-check-1234567890-extra-bytes-v6";
        assert!(url.len() > 106 && url.len() <= 134);
        let qr = QrCode::encode_bytes(url.as_bytes()).expect("v6 QR");
        assert_eq!(qr.version, 6);
        assert_eq!(qr.size, 41);
    }
}
