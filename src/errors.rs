// Copyright 2019. The Tari Project
// SPDX-License-Identifier: BSD-3-Clause

//! Errors used in the Tari Crypto crate

use alloc::string::String;

use snafu::prelude::*;
/// Errors encountered when creating of verifying range proofs
#[derive(Debug, Clone, Snafu, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RangeProofError {
    /// Cold not construct a range proof
    #[snafu(display("Could not construct range proof: `{reason}'"))]
    ProofConstructionError {
        /// The reason for the error
        reason: String,
    },
    /// The deserialization of the range proof failed
    #[snafu(display("The deserialization of the range proof failed"))]
    InvalidProof {},
    /// Invalid input was provided to the RangeProofService constructor
    #[snafu(display("Invalid input was provided to the RangeProofService constructor: `{reason}'"))]
    InitializationError {
        /// The reason for the error
        reason: String,
    },
    /// Invalid range proof provided
    #[snafu(display("Invalid range proof provided: `{reason}'"))]
    InvalidRangeProof {
        /// The reason for the error
        reason: String,
    },
    /// Invalid range proof rewind, the rewind keys provided must be invalid
    #[snafu(display("Invalid range proof rewind, the rewind keys provided must be invalid: `{reason}'"))]
    InvalidRewind {
        /// The reason for the error
        reason: String,
    },
    /// Inconsistent extension degree
    #[snafu(display("Inconsistent extension degree: `{reason}'"))]
    RPExtensionDegree {
        /// The reason for the error
        reason: String,
    },
    /// The mask and value do not open the commitment
    #[snafu(display("The mask and value do not open the commitment"))]
    InvalidMask {},
}

/// Errors encountered when committing values
#[derive(Debug, Clone, Snafu, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CommitmentError {
    /// Inconsistent extension degree
    #[snafu(display("Inconsistent extension degree: `{reason}'"))]
    CommitmentExtensionDegree {
        /// The reason for the error
        reason: String,
    },
    /// The blinding factor(s) and value do not open the commitment
    #[snafu(display("The blinding factor(s) and value do not open the commitment"))]
    InvalidOpening {},
    /// The commitment generators are not usable
    #[snafu(display("Invalid commitment generators: `{reason}'"))]
    InvalidGenerators {
        /// The reason for the error
        reason: String,
    },
}

/// Errors encountered when hashing
#[derive(Debug, Clone, Snafu, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HashingError {
    /// The input to the hashing function is too short
    #[snafu(display("The input to the hashing function is too short."))]
    InputTooShort {},
    /// Converting a byte string into a secret key failed
    #[snafu(display("Converting a byte string into a secret key failed. `{reason}'"))]
    ConversionFromBytes {
        /// The reason for the error
        reason: String,
    },
    /// The digest does not produce enough output
    #[snafu(display("The digest does not produce enough output. `{bytes}' bytes are required."))]
    DigestTooShort {
        /// The number of bytes required
        bytes: usize,
    },
}

/// Errors encountered when copying to a buffer
#[derive(Debug, Clone, Snafu, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SliceError {
    /// The requested fixed slice length exceeds the available slice length
    #[snafu(display("Cannot create fixed slice of length '{target}' from a slice of length '{provided}'"))]
    CopyFromSlice {
        /// The requested fixed slice length
        target: usize,
        /// The available slice length
        provided: usize,
    },
}

#[cfg(test)]
mod test {
    use alloc::string::ToString;

    use super::{HashingError, RangeProofError};

    #[test]
    fn range_proof_error_display_quotes_are_balanced() {
        let err = RangeProofError::InvalidRangeProof {
            reason: "bad proof".into(),
        };
        assert_eq!(err.to_string(), "Invalid range proof provided: `bad proof'");
    }

    #[test]
    fn hashing_error_display_spacing() {
        let short = HashingError::DigestTooShort { bytes: 64 };
        assert_eq!(
            short.to_string(),
            "The digest does not produce enough output. `64' bytes are required."
        );

        let conv = HashingError::ConversionFromBytes {
            reason: "non-canonical".into(),
        };
        assert_eq!(
            conv.to_string(),
            "Converting a byte string into a secret key failed. `non-canonical'"
        );
        assert_eq!(conv.clone(), conv);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn hashing_error_serde_roundtrip() {
        use tari_utilities::message_format::MessageFormat;

        let variants = [
            HashingError::InputTooShort {},
            HashingError::ConversionFromBytes {
                reason: "invalid scalar".into(),
            },
            HashingError::DigestTooShort { bytes: 64 },
        ];
        for err in variants {
            let json = err.to_json().unwrap();
            let decoded = HashingError::from_json(&json).unwrap();
            assert_eq!(decoded, err);
        }
    }
}
