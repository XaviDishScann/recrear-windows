//! pow de glibc (variante FMA de x86-64, la que usa V8 en Linux con CPU moderna) portado bit a bit.
//! Fuente: glibc sysdeps/ieee754/dbl-64/e_pow.c (ARM optimized-routines, LGPL-2.1+).
use crate::glibc_tab::*;

#[inline] fn d(b: u64) -> f64 { f64::from_bits(b) }
#[inline] fn fma(a: f64, b: f64, c: f64) -> f64 { a.mul_add(b, c) }
#[inline] fn top12(x: f64) -> u32 { (x.to_bits() >> 52) as u32 }

const N_LOG: u64 = 128;
const OFF: u64 = 0x3fe6955500000000;
const LN2HI: f64 = f64::from_bits(0x3fe62e42fefa3800);
const LN2LO: f64 = f64::from_bits(0x3d2ef35793c76730);

#[inline]
fn log_inline(ix: u64) -> (f64, f64) {
    let tmp = ix.wrapping_sub(OFF);
    let i = ((tmp >> (52 - 7)) % N_LOG) as usize;
    let k = (tmp as i64) >> 52;
    let iz = ix.wrapping_sub(tmp & (0xfffu64 << 52));
    let z = d(iz);
    let kd = k as f64;
    let invc = d(POW_TAB[i][0]); let logc = d(POW_TAB[i][1]); let logctail = d(POW_TAB[i][2]);
    let r = fma(z, invc, -1.0);
    let t1 = fma(kd, LN2HI, logc);
    let t2 = t1 + r;
    let lo1 = fma(kd, LN2LO, logctail);
    let lo2 = t1 - t2 + r;
    let a = |j: usize| d(POW_POLY[j]);
    let ar = a(0) * r;
    let ar2 = r * ar;
    let ar3 = r * ar2;
    let hi = t2 + ar2;
    let lo3 = fma(ar, r, -ar2);
    let lo4 = t2 - hi + ar2;
    let p = ar3 * fma(ar2, fma(ar2, fma(r, a(6), a(5)), fma(r, a(4), a(3))), fma(r, a(2), a(1)));
    let lo = lo1 + lo2 + lo3 + lo4 + p;
    let y = hi + lo;
    let tail = hi - y + lo;
    (y, tail)
}

const N_EXP: u64 = 128;
const INV_LN2N: f64 = 184.6649652337873; // 0x1.71547652b82fep0 * 128
const NEG_LN2HI_N: f64 = f64::from_bits(0xbf762e42fefa0000);
const NEG_LN2LO_N: f64 = f64::from_bits(0xbd0cf79abc9e3b3a);
const SHIFT: f64 = 6755399441055744.0; // 0x1.8p52
const SIGN_BIAS: u64 = 0x800 << 7;

fn specialcase(tmp: f64, sbits: u64, ki: u64) -> f64 {
    if ki & 0x80000000 == 0 {
        let sbits = sbits.wrapping_sub(1009u64 << 52);
        let scale = d(sbits);
        let y = fma(scale, tmp, scale);
        return y * f64::from_bits(0x7f00000000000000); // 0x1p1009
    }
    let sbits = sbits.wrapping_add(1022u64 << 52);
    let scale = d(sbits);
    let mut y = fma(scale, tmp, scale);
    if y.abs() < 1.0 {
        let one = if y < 0.0 { -1.0 } else { 1.0 };
        let mut lo = fma(scale, tmp, scale - y);
        let hi = one + y;
        lo = one - hi + y + lo;
        y = (hi + lo) - one;
        if y == 0.0 { y = d(sbits & 0x8000000000000000); }
    }
    f64::from_bits(0x0010000000000000) * y // 0x1p-1022
}

#[inline]
fn exp_inline(x: f64, xtail: f64, sign_bias: u64) -> f64 {
    let mut abstop = top12(x) & 0x7ff;
    let t54 = top12(f64::from_bits(0x3c90000000000000)); // 0x1p-54
    if abstop.wrapping_sub(t54) >= top12(512.0).wrapping_sub(t54) {
        if abstop.wrapping_sub(t54) >= 0x80000000 {
            let one = 1.0 + x;
            return if sign_bias != 0 { -one } else { one };
        }
        if abstop >= top12(1024.0) {
            let s = if sign_bias != 0 { -1.0 } else { 1.0 };
            return if x.to_bits() >> 63 != 0 { s * 0.0 } else { s * f64::INFINITY };
        }
        abstop = 0;
    }
    let z = INV_LN2N * x;
    let mut kd = z + SHIFT;
    let ki = kd.to_bits();
    kd -= SHIFT;
    let mut r = fma(kd, NEG_LN2LO_N, fma(kd, NEG_LN2HI_N, x));
    r += xtail;
    let idx = (2 * (ki % N_EXP)) as usize;
    let top = ki.wrapping_add(sign_bias) << (52 - 7);
    let tail = d(EXP_TAB[idx]);
    let sbits = EXP_TAB[idx + 1].wrapping_add(top);
    let r2 = r * r;
    let c = |j: usize| d(EXP_POLY[j]);
    let tmp = fma(r2 * r2, fma(r, c(3), c(2)), fma(r2, fma(r, c(1), c(0)), tail + r));
    if abstop == 0 { return specialcase(tmp, sbits, ki); }
    let scale = d(sbits);
    fma(scale, tmp, scale)
}

fn checkint(iy: u64) -> i32 {
    let e = (iy >> 52 & 0x7ff) as i32;
    if e < 0x3ff { return 0; }
    if e > 0x3ff + 52 { return 2; }
    if iy & ((1u64 << (0x3ff + 52 - e)) - 1) != 0 { return 0; }
    if iy & (1u64 << (0x3ff + 52 - e)) != 0 { return 1; }
    2
}
#[inline] fn zeroinfnan(i: u64) -> bool { (2u64.wrapping_mul(i)).wrapping_sub(1) >= 2 * f64::INFINITY.to_bits() - 1 }

/// pow(x, y) idéntico al de glibc 2.28+ (ruta con FMA).
pub fn pow(x: f64, y: f64) -> f64 {
    let mut sign_bias = 0u64;
    let mut ix = x.to_bits(); let iy = y.to_bits();
    let mut topx = top12(x); let topy = top12(y);
    if topx.wrapping_sub(1) >= 0x7ff - 1 || (topy & 0x7ff).wrapping_sub(0x3be) >= 0x43e - 0x3be {
        if zeroinfnan(iy) {
            if 2u64.wrapping_mul(iy) == 0 { return 1.0; }
            if ix == 1.0f64.to_bits() { return 1.0; }
            if 2u64.wrapping_mul(ix) > 2 * f64::INFINITY.to_bits() || 2u64.wrapping_mul(iy) > 2 * f64::INFINITY.to_bits() { return x + y; }
            if 2u64.wrapping_mul(ix) == 2 * 1.0f64.to_bits() { return 1.0; }
            if (2u64.wrapping_mul(ix) < 2 * 1.0f64.to_bits()) == (iy >> 63 == 0) { return 0.0; }
            return y * y;
        }
        if zeroinfnan(ix) {
            let mut x2 = x * x;
            if ix >> 63 != 0 && checkint(iy) == 1 { x2 = -x2; }
            return if iy >> 63 != 0 { 1.0 / x2 } else { x2 };
        }
        if ix >> 63 != 0 {
            let yint = checkint(iy);
            if yint == 0 { return f64::NAN; }
            if yint == 1 { sign_bias = SIGN_BIAS; }
            ix &= 0x7fffffffffffffff;
            topx &= 0x7ff;
        }
        if (topy & 0x7ff).wrapping_sub(0x3be) >= 0x43e - 0x3be {
            if ix == 1.0f64.to_bits() { return 1.0; }
            if (topy & 0x7ff) < 0x3be {
                return if ix > 1.0f64.to_bits() { 1.0 + y } else { 1.0 - y };
            }
            return if (ix > 1.0f64.to_bits()) == (topy < 0x800) { f64::INFINITY } else { 0.0 };
        }
        if topx == 0 {
            ix = (x * f64::from_bits(0x4330000000000000)).to_bits(); // 0x1p52
            ix &= 0x7fffffffffffffff;
            ix = ix.wrapping_sub(52u64 << 52);
        }
    }
    let (hi, lo) = log_inline(ix);
    let ehi = y * hi;
    let elo = fma(y, lo, fma(y, hi, -ehi));
    exp_inline(ehi, elo, sign_bias)
}
