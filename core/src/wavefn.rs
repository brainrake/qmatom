// CPU-side wavefunction math, ported exactly from AtomViewer.java.
// The GPU shader evaluates the wavefunction analytically; these routines
// drive the calibration loop (brightness, scale, bound radius) and charts.

pub const PI: f64 = std::f64::consts::PI;

pub fn factorial(f: u32) -> f64 {
    let mut res = 1.0;
    let mut f = f as i64;
    while f > 1 {
        res *= f as f64;
        f -= 1;
    }
    res
}

/// Confluent hypergeometric series M(a; c; z); for orbital states
/// a = l+1-n <= 0 so the series terminates exactly.
pub fn hypser(mut a: f64, mut c: f64, z: f64) -> f64 {
    let mut fac = 1.0;
    let mut result = 1.0;
    for n in 1..=1000 {
        fac *= a * z / (n as f64 * c);
        if fac == 0.0 {
            return result;
        }
        result += fac;
        a += 1.0;
        c += 1.0;
    }
    0.0 // convergence failure
}

/// Associated Legendre P_l^m(x), Numerical Recipes (no Condon-Shortley).///
pub fn plgndr(l: i32, m: i32, x: f64) -> f64 {
    if m < 0 || m > l || x.abs() > 1.0 {
        return 0.0;
    }
    let mut pmm = 1.0;
    if m > 0 {
        let somx2 = ((1.0 - x) * (1.0 + x)).sqrt();
        let mut fact = 1.0;
        for _i in 1..=m {
            pmm *= -fact * somx2;
            fact += 2.0;
        }
    }
    if l == m {
        return pmm;
    }
    let mut pmmp1 = x * (2 * m + 1) as f64 * pmm;
    if l == m + 1 {
        return pmmp1;
    }
    let mut pll = 0.0;
    for ll in (m + 2)..=l {
        pll = (x * (2 * ll - 1) as f64 * pmmp1 - (ll + m - 1) as f64 * pmm) / (ll - m) as f64;
        pmm = pmmp1;
        pmmp1 = pll;
    }
    pll
}

pub fn radial_norm(n: i32, l: i32) -> f64 {
    let (n, l) = (n as u32, l as u32);
    (4.0 * factorial(n + l) / ((n * n * n * n) as f64 * factorial(n - l - 1))).sqrt()
        / factorial(2 * l + 1)
}

pub fn spherical_norm(l: i32, m: i32) -> f64 {
    let (l, m) = (l as u32, m as u32);
    (((2 * l + 1) as f64) * factorial(l - m) / (4.0 * PI * factorial(l + m))).sqrt()
}

/// R_nl(r) alone (spherical-harmonic norm divided out), as in getBoundRadius.
pub fn radial_value(n: i32, l: i32, r: f64) -> f64 {
    let rho = 2.0 * r / n as f64;
    let rhol = rho.powi(l) * radial_norm(n, l);
    hypser((l + 1 - n) as f64, (2 * l + 2) as f64, rho) * rhol * (-rho / 2.0).exp()
}

/// Classical turning radius from Veff(r) = E: -1/r + l(l+1)/2r^2 = 1/2n^2.
pub fn scale_radius(n: i32, l: i32) -> f64 {
    let b0 = -((n * n) as f64) * 2.0;
    let c0 = (l * (l + 1)) as f64 * (n * n) as f64;
    0.5 * (-b0 + (b0 * b0 - 4.0 * c0).sqrt())
}

/// brightnessCache for one (n, l): weighted mean square of the radial
/// function over the same grid the Java used (data_size points, spacing
/// scale/data_size).
pub fn brightness_cache(n: i32, l: i32, d: f64, data_size: usize) -> f64 {
    let mut avgsq = 0.0;
    let mut vol = 0.0;
    for x in 0..data_size {
        let r = x as f64 * d + 1e-8;
        let val = radial_value(n, l, r);
        avgsq += val * val * val * val * (x * x) as f64;
        vol += (x * x) as f64;
    }
    avgsq / vol
}

/// Outermost radius (atomic units) where the radial envelope squared times
/// brightness still exceeds 32 -- replicates getBoundRadius.
pub fn bound_radius(n: i32, l: i32, d: f64, data_size: usize, brightness: f64) -> f64 {
    let mut outer = 0usize;
    for i in 0..data_size {
        let r = i as f64 * d + 1e-8;
        let v = radial_value(n, l, r);
        if v * v * brightness > 32.0 {
            outer = i;
        }
    }
    outer as f64 * d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() < eps, "{a} vs {b}");
    }

    #[test]
    fn radial_1s_value() {
        // R_10(1) = 2 e^-1
        close(radial_value(1, 0, 1.0), 2.0 * (-1.0f64).exp(), 1e-12);
    }

    #[test]
    fn radial_norm_1s() {
        close(radial_norm(1, 0), 2.0, 1e-12);
    }

    #[test]
    fn spherical_norm_00() {
        close(spherical_norm(0, 0), 1.0 / (4.0 * PI).sqrt(), 1e-12);
    }

    #[test]
    fn legendre_values() {
        close(plgndr(1, 1, 0.5), -(3.0f64).sqrt() / 2.0, 1e-12);
        close(plgndr(2, 2, 0.5), 2.25, 1e-12);
        close(plgndr(3, 2, 0.5), 5.625, 1e-12);
        close(plgndr(2, 0, 0.5), -0.125, 1e-12);
        close(
            plgndr(3, 0, 0.25),
            (5.0 * 0.25f64.powi(3) - 3.0 * 0.25) / 2.0,
            1e-12,
        );
    }

    #[test]
    fn kummer_terminates() {
        close(hypser(0.0, 2.0, 3.7), 1.0, 1e-15);
        // M(-2; c; z) = 1 - 2z/c + z^2/(c(c+1))
        let (c, z) = (4.0, 0.7);
        close(
            hypser(-2.0, c, z),
            1.0 - 2.0 * z / c + z * z / (c * (c + 1.0)),
            1e-12,
        );
    }

    #[test]
    fn turning_radius() {
        // n=1,l=0: Veff = -1/r, E=-1/2 => r=2
        close(scale_radius(1, 0), 2.0, 1e-12);
    }
}
