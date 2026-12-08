/*
 * Copyright (c) 2026-present, the Ladybird developers.
 * Copyright (c) 2022, Gregory Bertilson <zaggy1024@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use libipc_rust::wire::{Decode, DecodeError, Decoder, Encode, EncodeError, Encoder};
use std::fmt;

// CICP is defined by H.273:
// https://www.itu.int/rec/T-REC-H.273/en
// See the Section 8.
// Current edition is from 07/21.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Encode, Decode)]
pub struct ColorPrimaries(u8);

#[allow(non_upper_case_globals)]
impl ColorPrimaries {
    // Reserved
    pub const BT709: Self = Self(1);
    pub const Unspecified: Self = Self(2); // Used by codecs to indicate that an alternative value may be used.
    // Reserved
    pub const BT470M: Self = Self(4);
    pub const BT470BG: Self = Self(5);
    pub const BT601: Self = Self(6);
    pub const SMPTE240: Self = Self(7);
    pub const GenericFilm: Self = Self(8);
    pub const BT2020: Self = Self(9);
    pub const XYZ: Self = Self(10);
    pub const SMPTE431: Self = Self(11);
    pub const SMPTE432: Self = Self(12);
    pub const EBU3213: Self = Self(22);

    pub const fn from_underlying(value: u8) -> Self {
        Self(value)
    }

    pub const fn to_underlying(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Encode, Decode)]
pub struct TransferCharacteristics(u8);

#[allow(non_upper_case_globals)]
impl TransferCharacteristics {
    // Reserved
    pub const BT709: Self = Self(1);
    pub const Unspecified: Self = Self(2); // Used by codecs to indicate that an alternative value may be used
    // Reserved
    pub const BT470M: Self = Self(4);
    pub const BT470BG: Self = Self(5);
    pub const BT601: Self = Self(6); // BT.601 or Rec. 601
    pub const SMPTE240: Self = Self(7);
    pub const Linear: Self = Self(8);
    pub const Log100: Self = Self(9);
    pub const Log100Sqrt10: Self = Self(10);
    pub const IEC61966: Self = Self(11);
    pub const BT1361: Self = Self(12);
    pub const SRGB: Self = Self(13);
    pub const BT2020BitDepth10: Self = Self(14);
    pub const BT2020BitDepth12: Self = Self(15);
    pub const SMPTE2084: Self = Self(16); // Also known as PQ
    pub const SMPTE428: Self = Self(17);
    pub const HLG: Self = Self(18);

    pub const fn from_underlying(value: u8) -> Self {
        Self(value)
    }

    pub const fn to_underlying(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Encode, Decode)]
pub struct MatrixCoefficients(u8);

#[allow(non_upper_case_globals)]
impl MatrixCoefficients {
    pub const Identity: Self = Self(0);
    pub const BT709: Self = Self(1);
    pub const Unspecified: Self = Self(2); // Used by codecs to indicate that an alternative value may be used.
    // Reserved
    pub const FCC: Self = Self(4);
    pub const BT470BG: Self = Self(5);
    pub const BT601: Self = Self(6);
    pub const SMPTE240: Self = Self(7);
    pub const YCgCo: Self = Self(8);
    pub const BT2020NonConstantLuminance: Self = Self(9);
    pub const BT2020ConstantLuminance: Self = Self(10);
    pub const SMPTE2085: Self = Self(11);
    pub const ChromaticityDerivedNonConstantLuminance: Self = Self(12);
    pub const ChromaticityDerivedConstantLuminance: Self = Self(13);
    pub const ICtCp: Self = Self(14);

    pub const fn from_underlying(value: u8) -> Self {
        Self(value)
    }

    pub const fn to_underlying(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Encode, Decode)]
pub struct VideoFullRangeFlag(u8);

#[allow(non_upper_case_globals)]
impl VideoFullRangeFlag {
    pub const Studio: Self = Self(0); // Y range 16..235, UV range 16..240
    pub const Full: Self = Self(1); // 0..255
    pub const Unspecified: Self = Self(2); // Used by codecs to indicate that an alternative value may be used.

    pub const fn from_underlying(value: u8) -> Self {
        Self(value)
    }

    pub const fn to_underlying(self) -> u8 {
        self.0
    }
}

pub const fn color_primaries_valid(color_primaries: ColorPrimaries) -> bool {
    match color_primaries {
        ColorPrimaries::Unspecified => false,
        ColorPrimaries::BT709
        | ColorPrimaries::BT470M
        | ColorPrimaries::BT470BG
        | ColorPrimaries::BT601
        | ColorPrimaries::SMPTE240
        | ColorPrimaries::GenericFilm
        | ColorPrimaries::BT2020
        | ColorPrimaries::XYZ
        | ColorPrimaries::SMPTE431
        | ColorPrimaries::SMPTE432
        | ColorPrimaries::EBU3213 => true,
        _ => false,
    }
}

pub const fn transfer_characteristics_valid(transfer_characteristics: TransferCharacteristics) -> bool {
    match transfer_characteristics {
        TransferCharacteristics::Unspecified => false,
        TransferCharacteristics::BT709
        | TransferCharacteristics::BT470M
        | TransferCharacteristics::BT470BG
        | TransferCharacteristics::BT601
        | TransferCharacteristics::SMPTE240
        | TransferCharacteristics::Linear
        | TransferCharacteristics::Log100
        | TransferCharacteristics::Log100Sqrt10
        | TransferCharacteristics::IEC61966
        | TransferCharacteristics::BT1361
        | TransferCharacteristics::SRGB
        | TransferCharacteristics::BT2020BitDepth10
        | TransferCharacteristics::BT2020BitDepth12
        | TransferCharacteristics::SMPTE2084
        | TransferCharacteristics::SMPTE428
        | TransferCharacteristics::HLG => true,
        _ => false,
    }
}

pub const fn matrix_coefficients_valid(matrix_coefficients: MatrixCoefficients) -> bool {
    match matrix_coefficients {
        MatrixCoefficients::Unspecified => false,
        MatrixCoefficients::Identity
        | MatrixCoefficients::BT709
        | MatrixCoefficients::FCC
        | MatrixCoefficients::BT470BG
        | MatrixCoefficients::BT601
        | MatrixCoefficients::SMPTE240
        | MatrixCoefficients::YCgCo
        | MatrixCoefficients::BT2020NonConstantLuminance
        | MatrixCoefficients::BT2020ConstantLuminance
        | MatrixCoefficients::SMPTE2085
        | MatrixCoefficients::ChromaticityDerivedNonConstantLuminance
        | MatrixCoefficients::ChromaticityDerivedConstantLuminance
        | MatrixCoefficients::ICtCp => true,
        _ => false,
    }
}

pub const fn video_full_range_flag_valid(video_full_range_flag: VideoFullRangeFlag) -> bool {
    match video_full_range_flag {
        VideoFullRangeFlag::Unspecified => false,
        VideoFullRangeFlag::Studio | VideoFullRangeFlag::Full => true,
        _ => false,
    }
}

// https://en.wikipedia.org/wiki/Coding-independent_code_points
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CodingIndependentCodePoints {
    color_primaries: ColorPrimaries,
    transfer_characteristics: TransferCharacteristics,
    matrix_coefficients: MatrixCoefficients,
    video_full_range_flag: VideoFullRangeFlag,
}

impl Default for CodingIndependentCodePoints {
    fn default() -> Self {
        Self {
            color_primaries: ColorPrimaries::Unspecified,
            transfer_characteristics: TransferCharacteristics::Unspecified,
            matrix_coefficients: MatrixCoefficients::Unspecified,
            video_full_range_flag: VideoFullRangeFlag::Unspecified,
        }
    }
}

impl CodingIndependentCodePoints {
    pub const fn new(
        color_primaries: ColorPrimaries,
        transfer_characteristics: TransferCharacteristics,
        matrix_coefficients: MatrixCoefficients,
        video_full_range_flag: VideoFullRangeFlag,
    ) -> Self {
        Self {
            color_primaries,
            transfer_characteristics,
            matrix_coefficients,
            video_full_range_flag,
        }
    }

    pub const fn color_primaries(&self) -> ColorPrimaries {
        self.color_primaries
    }

    pub const fn set_color_primaries(&mut self, value: ColorPrimaries) {
        self.color_primaries = value;
    }

    pub const fn transfer_characteristics(&self) -> TransferCharacteristics {
        self.transfer_characteristics
    }

    pub const fn set_transfer_characteristics(&mut self, value: TransferCharacteristics) {
        self.transfer_characteristics = value;
    }

    pub const fn matrix_coefficients(&self) -> MatrixCoefficients {
        self.matrix_coefficients
    }

    pub const fn set_matrix_coefficients(&mut self, value: MatrixCoefficients) {
        self.matrix_coefficients = value;
    }

    pub const fn video_full_range_flag(&self) -> VideoFullRangeFlag {
        self.video_full_range_flag
    }

    pub const fn set_video_full_range_flag(&mut self, value: VideoFullRangeFlag) {
        self.video_full_range_flag = value;
    }

    pub const fn is_valid_or_unspecified(&self) -> bool {
        (color_primaries_valid(self.color_primaries)
            || self.color_primaries.to_underlying() == ColorPrimaries::Unspecified.to_underlying())
            && (transfer_characteristics_valid(self.transfer_characteristics)
                || self.transfer_characteristics.to_underlying()
                    == TransferCharacteristics::Unspecified.to_underlying())
            && (matrix_coefficients_valid(self.matrix_coefficients)
                || self.matrix_coefficients.to_underlying() == MatrixCoefficients::Unspecified.to_underlying())
            && (video_full_range_flag_valid(self.video_full_range_flag)
                || self.video_full_range_flag.to_underlying() == VideoFullRangeFlag::Unspecified.to_underlying())
    }

    pub const fn adopt_specified_values(&mut self, cicp: CodingIndependentCodePoints) {
        if color_primaries_valid(cicp.color_primaries()) {
            self.set_color_primaries(cicp.color_primaries());
        }
        if transfer_characteristics_valid(cicp.transfer_characteristics()) {
            self.set_transfer_characteristics(cicp.transfer_characteristics());
        }
        if matrix_coefficients_valid(cicp.matrix_coefficients()) {
            self.set_matrix_coefficients(cicp.matrix_coefficients());
        }
        if video_full_range_flag_valid(cicp.video_full_range_flag()) {
            self.set_video_full_range_flag(cicp.video_full_range_flag());
        }
    }
}

pub const fn color_primaries_to_string(color_primaries: ColorPrimaries) -> &'static str {
    match color_primaries {
        ColorPrimaries::BT709 => "BT.709",
        ColorPrimaries::Unspecified => "Unspecified",
        ColorPrimaries::BT470M => "BT.470 M",
        ColorPrimaries::BT470BG => "BT.470 B/G",
        ColorPrimaries::BT601 => "BT.601",
        ColorPrimaries::SMPTE240 => "SMPTE 240M",
        ColorPrimaries::GenericFilm => "Film",
        ColorPrimaries::BT2020 => "BT.2020",
        ColorPrimaries::XYZ => "XYZ",
        ColorPrimaries::SMPTE431 => "DCI-P3",
        ColorPrimaries::SMPTE432 => "Display P3",
        ColorPrimaries::EBU3213 => "EBU 3213",
        _ => "Reserved",
    }
}

pub const fn transfer_characteristics_to_string(transfer_characteristics: TransferCharacteristics) -> &'static str {
    match transfer_characteristics {
        TransferCharacteristics::BT709 => "BT.709",
        TransferCharacteristics::Unspecified => "Unspecified",
        TransferCharacteristics::BT470M => "Gamma 2.2",
        TransferCharacteristics::BT470BG => "Gamma 2.8",
        TransferCharacteristics::BT601 => "BT.601",
        TransferCharacteristics::SMPTE240 => "SMPTE 240M",
        TransferCharacteristics::Linear => "Linear",
        TransferCharacteristics::Log100 => "Log 100:1",
        TransferCharacteristics::Log100Sqrt10 => "Log 316:1",
        TransferCharacteristics::IEC61966 => "xvYCC",
        TransferCharacteristics::BT1361 => "BT.1361",
        TransferCharacteristics::SRGB => "sRGB",
        TransferCharacteristics::BT2020BitDepth10 => "BT.2020 (10-bit)",
        TransferCharacteristics::BT2020BitDepth12 => "BT.2020 (12-bit)",
        TransferCharacteristics::SMPTE2084 => "PQ",
        TransferCharacteristics::SMPTE428 => "SMPTE 428",
        TransferCharacteristics::HLG => "HLG",
        _ => "Reserved",
    }
}

pub const fn matrix_coefficients_to_string(matrix_coefficients: MatrixCoefficients) -> &'static str {
    match matrix_coefficients {
        MatrixCoefficients::Identity => "Identity",
        MatrixCoefficients::BT709 => "BT.709",
        MatrixCoefficients::Unspecified => "Unspecified",
        MatrixCoefficients::FCC => "FCC",
        MatrixCoefficients::BT470BG => "BT.470 B/G",
        MatrixCoefficients::BT601 => "BT.601",
        MatrixCoefficients::SMPTE240 => "SMPTE 240M",
        MatrixCoefficients::YCgCo => "YCgCo",
        MatrixCoefficients::BT2020NonConstantLuminance => "BT.2020 (NCL)",
        MatrixCoefficients::BT2020ConstantLuminance => "BT.2020 (CL)",
        MatrixCoefficients::SMPTE2085 => "SMPTE 2085",
        MatrixCoefficients::ChromaticityDerivedNonConstantLuminance => "Chromaticity-derived (NCL)",
        MatrixCoefficients::ChromaticityDerivedConstantLuminance => "Chromaticity-derived (CL)",
        MatrixCoefficients::ICtCp => "ICtCp",
        _ => "Reserved",
    }
}

pub const fn video_full_range_flag_to_string(video_full_range_flag: VideoFullRangeFlag) -> &'static str {
    match video_full_range_flag {
        VideoFullRangeFlag::Studio => "Studio",
        VideoFullRangeFlag::Full => "Full",
        VideoFullRangeFlag::Unspecified => "Unspecified",
        _ => "Unknown",
    }
}

impl fmt::Display for ColorPrimaries {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(color_primaries_to_string(*self))
    }
}

impl fmt::Display for TransferCharacteristics {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(transfer_characteristics_to_string(*self))
    }
}

impl fmt::Display for MatrixCoefficients {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(matrix_coefficients_to_string(*self))
    }
}

impl fmt::Display for VideoFullRangeFlag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(video_full_range_flag_to_string(*self))
    }
}

impl fmt::Display for CodingIndependentCodePoints {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "CICP {{ CP = {}, TC = {}, MC = {}, Range = {} }}",
            self.color_primaries(),
            self.transfer_characteristics(),
            self.matrix_coefficients(),
            self.video_full_range_flag()
        )
    }
}

impl Encode for CodingIndependentCodePoints {
    fn encode(&self, encoder: &mut Encoder) -> Result<(), EncodeError> {
        encoder.encode(&self.color_primaries())?;
        encoder.encode(&self.transfer_characteristics())?;
        encoder.encode(&self.matrix_coefficients())?;
        encoder.encode(&self.video_full_range_flag())?;
        Ok(())
    }
}

impl Decode for CodingIndependentCodePoints {
    const MIN_ENCODED_SIZE: usize = 4;

    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, DecodeError> {
        let cicp = CodingIndependentCodePoints::new(
            decoder.decode::<ColorPrimaries>()?,
            decoder.decode::<TransferCharacteristics>()?,
            decoder.decode::<MatrixCoefficients>()?,
            decoder.decode::<VideoFullRangeFlag>()?,
        );
        if !cicp.is_valid_or_unspecified() {
            return Err(DecodeError::InvalidValue("IPC: Invalid CICP metadata"));
        }
        Ok(cicp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_points_go_as_their_four_bytes() {
        let cicp = CodingIndependentCodePoints::new(
            ColorPrimaries::BT2020,
            TransferCharacteristics::SMPTE2084,
            MatrixCoefficients::BT2020NonConstantLuminance,
            VideoFullRangeFlag::Studio,
        );
        let mut encoder = Encoder::new();
        encoder.encode(&cicp).unwrap();
        let (bytes, _) = encoder.finish();
        assert_eq!(bytes, [9u8, 16, 9, 0]);
        assert_eq!(
            Decoder::new(&bytes, []).decode::<CodingIndependentCodePoints>(),
            Ok(cicp)
        );

        let unspecified = [2u8, 2, 2, 2];
        assert_eq!(
            Decoder::new(&unspecified, []).decode::<CodingIndependentCodePoints>(),
            Ok(CodingIndependentCodePoints::default())
        );
    }

    #[test]
    fn reserved_code_points_are_refused() {
        for bytes in [
            [0u8, 1, 1, 0],
            [1, 3, 1, 0],
            [1, 1, 3, 0],
            [1, 1, 1, 3],
            [23, 1, 1, 0],
            [1, 19, 1, 0],
            [1, 1, 15, 0],
        ] {
            assert_eq!(
                Decoder::new(&bytes, []).decode::<CodingIndependentCodePoints>(),
                Err(DecodeError::InvalidValue("IPC: Invalid CICP metadata"))
            );
        }
        assert_eq!(
            Decoder::new(&[1, 1, 1], []).decode::<CodingIndependentCodePoints>(),
            Err(DecodeError::UnexpectedEnd)
        );
    }

    #[test]
    fn code_points_that_name_nothing_are_formatted_as_reserved() {
        assert_eq!(ColorPrimaries::from_underlying(3).to_string(), "Reserved");
        assert_eq!(TransferCharacteristics::from_underlying(0).to_string(), "Reserved");
        assert_eq!(MatrixCoefficients::from_underlying(3).to_string(), "Reserved");
        assert_eq!(VideoFullRangeFlag::from_underlying(3).to_string(), "Unknown");
        assert_eq!(
            CodingIndependentCodePoints::default().to_string(),
            "CICP { CP = Unspecified, TC = Unspecified, MC = Unspecified, Range = Unspecified }"
        );
    }
}
