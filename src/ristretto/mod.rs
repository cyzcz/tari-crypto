// Copyright 2019 The Tari Project
// SPDX-License-Identifier: BSD-3-Clause

//! This module contains implementations using the Ristretto curve.

#[cfg(feature = "bulletproofs_plus")]
pub mod bulletproofs_plus;
pub mod constants;
pub mod pedersen;
mod ristretto_com_and_pub_sig;
mod ristretto_com_sig;
pub mod ristretto_keys;
mod ristretto_sig;
#[cfg(feature = "serde")]
pub mod serialize;

pub use self::{
    ristretto_com_and_pub_sig::{CompressedRistrettoComAndPubSig, RistrettoComAndPubSig},
    ristretto_com_sig::RistrettoComSig,
    ristretto_keys::{RistrettoPublicKey, RistrettoSecretKey},
    ristretto_sig::{CompressedRistrettoSchnorr, RistrettoSchnorr, RistrettoSchnorrWithDomain},
};
use crate::{
    compressed_key::CompressedKey,
    signatures::{CompressedCommitmentSignature, CompressedSchnorrSignature},
};

/// A compressed Ristretto public key.
pub type CompressedRistrettoPublicKey = CompressedKey<RistrettoPublicKey>;

/// A compressed commitment signature implementation on Ristretto.
pub type CompressedRistrettoComSig = CompressedCommitmentSignature<RistrettoPublicKey, RistrettoSecretKey>;

/// A compressed Schnorr signature implementation on Ristretto with a custom domain separation tag.
pub type CompressedRistrettoSchnorrWithDomain<H> =
    CompressedSchnorrSignature<RistrettoPublicKey, RistrettoSecretKey, H>;

// test modules
#[cfg(test)]
mod test_common;
