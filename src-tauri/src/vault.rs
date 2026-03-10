// src/vault.rs
use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit},
    Aes256Gcm, Key, Nonce,
};
use argon2::{
    password_hash::{rand_core::OsRng as ArgonRng, PasswordHasher, SaltString},
    Argon2,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("Encryption failed")]
    EncryptionFailed,
    #[error("Decryption failed / Invalid password")]
    DecryptionFailed,
    #[error("Key derivation failed")]
    KeyDerivationFailed,
}

#[derive(Serialize, Deserialize)]
pub struct EncryptedBlob {
    nonce: [u8; 12],
    ciphertext: Vec<u8>,
}

pub struct Vault {
    data_key: Key<Aes256Gcm>, // 32 bytes
}

impl Vault {
    /// Creates a new vault and derives the master key from the password.
    /// In a real app, you would load the salt and encrypted data key from disk,
    /// then decrypt the data key using the password.
    pub fn new(password: &str, salt: &str) -> Result<Self, VaultError> {
        let argon2 = Argon2::default();
        let salt_str = SaltString::from_b64(salt)
            .map_err(|_| VaultError::KeyDerivationFailed)?;

        let password_hash = argon2
            .hash_password(password.as_bytes(), &salt_str)
            .map_err(|_| VaultError::KeyDerivationFailed)?;

        // Use the raw hash output as the 32-byte master key
        let hash = password_hash.hash.ok_or(VaultError::KeyDerivationFailed)?;
        let master_key = Key::<Aes256Gcm>::from_slice(hash.as_bytes());

        // For this implementation, we just use the master key directly as the data key
        // In a full implementation: Master Key -> Decrypts Data Key -> Decrypts Data
        let mut data_key = Key::<Aes256Gcm>::default();
        data_key.copy_from_slice(master_key);

        Ok(Self { data_key })
    }

    /// Helper to generate a new random salt
    pub fn generate_salt() -> String {
        SaltString::generate(&mut ArgonRng).as_str().to_string()
    }

    pub fn encrypt<T: Serialize>(&self, data: &T) -> Result<EncryptedBlob, VaultError> {
        let serialized = serde_json::to_vec(data).map_err(|_| VaultError::EncryptionFailed)?;
        
        let cipher = Aes256Gcm::new(&self.data_key);
        let nonce = Aes256Gcm::generate_nonce(&mut ArgonRng); // 96-bits; unique per message

        let ciphertext = cipher
            .encrypt(&nonce, serialized.as_ref())
            .map_err(|_| VaultError::EncryptionFailed)?;

        let mut nonce_arr = [0u8; 12];
        nonce_arr.copy_from_slice(nonce.as_slice());

        Ok(EncryptedBlob {
            nonce: nonce_arr,
            ciphertext,
        })
    }

    pub fn decrypt<T: for<'de> Deserialize<'de>>(&self, blob: &EncryptedBlob) -> Result<T, VaultError> {
        let cipher = Aes256Gcm::new(&self.data_key);
        let nonce = Nonce::from_slice(&blob.nonce);

        let plaintext = cipher
            .decrypt(nonce, blob.ciphertext.as_ref())
            .map_err(|_| VaultError::DecryptionFailed)?;

        serde_json::from_slice(&plaintext).map_err(|_| VaultError::DecryptionFailed)
    }
}
