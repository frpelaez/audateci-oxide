use std::f64::consts::PI;

use thiserror::Error;

use crate::complex::c128;

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum FftError {
    #[error("FFT input cannot be empty")]
    EmptySlice,
    #[error("FFT input length must be a power of two")]
    NonPowerOfTwo,
}

pub fn fft_in_place(input: &mut [c128]) -> Result<(), FftError> {
    if input.is_empty() {
        return Err(FftError::EmptySlice);
    }
    if !input.len().is_power_of_two() {
        return Err(FftError::NonPowerOfTwo);
    }
    if input.len() == 1 {
        return Ok(());
    }

    bit_reverse(input);
    let n = input.len();
    let log2n = n.ilog2();
    for s in 1..=log2n {
        let m = 1 << s;
        let m2 = m >> 1;
        let omega_m = (-2.0 * PI / m as f64 * c128::IM_UNIT).exp();
        let mut i = 0;
        while i < n {
            let mut omega = c128::ONE;
            for j in 0..m2 {
                let t = omega * input[i + j + m2];
                let u = input[i + j];
                input[i + j] = u + t;
                input[i + j + m2] = u - t;
                omega *= omega_m;
            }
            i += m;
        }
    }

    Ok(())
}

pub fn fft(input: &[c128]) -> Result<Vec<c128>, FftError> {
    let mut output = input.to_vec();
    fft_in_place(&mut output)?;
    Ok(output)
}

pub fn apply_hanning_window(input: &mut [f64]) {
    let n = input.len();
    if n < 2 {
        return;
    }
    for (i, value) in input.iter_mut().enumerate() {
        *value *= 0.5 * (1.0 - (2.0 * PI * i as f64 / (n - 1) as f64).cos())
    }
}

fn bit_reverse(slice: &mut [c128]) {
    let n = slice.len();
    let mut reversed = 0;
    for index in 1..n {
        // Increment the reversed index, carrying from the most significant bit.
        let mut bit = n >> 1;
        while reversed & bit != 0 {
            reversed ^= bit;
            bit >>= 1;
        }
        reversed ^= bit;
        if index < reversed {
            slice.swap(index, reversed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hann_window_tapers_ends_and_preserves_center() {
        let mut samples = [1.0; 5];
        apply_hanning_window(&mut samples);
        for (actual, expected) in samples.into_iter().zip([0.0, 0.5, 1.0, 0.5, 0.0]) {
            assert!((actual - expected).abs() < 1e-12);
        }

        let mut single = [0.75];
        apply_hanning_window(&mut single);
        assert_eq!(single, [0.75]);
    }

    #[test]
    fn bit_reversal_orders_eight_elements() {
        let mut values: Vec<_> = (0..8).map(|i| c128::from(i as f64)).collect();
        bit_reverse(&mut values);
        let indices: Vec<_> = values.iter().map(|value| value.re as usize).collect();
        assert_eq!(indices, [0, 4, 2, 6, 1, 5, 3, 7]);
    }

    #[test]
    fn fft_of_impulse_is_constant() {
        let mut values = [c128::ONE, c128::ZERO, c128::ZERO, c128::ZERO];
        fft_in_place(&mut values).unwrap();
        assert_eq!(values, [c128::ONE; 4]);
    }

    #[test]
    fn fft_matches_direct_dft() {
        let input = [
            c128::new(1.0, 0.0),
            c128::new(2.0, -1.0),
            c128::new(-3.0, 0.5),
            c128::new(0.0, 4.0),
            c128::new(2.5, -2.0),
            c128::new(-1.0, 1.0),
            c128::new(0.25, 3.0),
            c128::new(5.0, -0.5),
        ];
        let actual = fft(&input).unwrap();
        for (k, value) in actual.iter().enumerate() {
            let expected = input
                .iter()
                .enumerate()
                .map(|(t, sample)| {
                    *sample * c128::from_polar(1.0, -2.0 * PI * (k * t) as f64 / input.len() as f64)
                })
                .fold(c128::ZERO, |sum, term| sum + term);
            assert!(
                (*value - expected).abs() < 1e-12,
                "bin {k}: {value} != {expected}"
            );
        }
    }
}
