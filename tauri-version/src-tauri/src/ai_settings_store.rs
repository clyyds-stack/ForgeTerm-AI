use ai_operations_assistant::{AiProviderSettings, LocalOperationsMemory};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

pub fn load_ai_provider_settings() -> Result<AiProviderSettings, String> {
    let path = ai_provider_settings_path();
    match std::fs::read_to_string(&path) {
        Ok(json) => AiProviderSettings::from_json(&json),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(AiProviderSettings::default())
        }
        Err(error) => Err(error.to_string()),
    }
}

pub fn save_ai_provider_settings(settings: &AiProviderSettings) -> Result<(), String> {
    let json = settings.to_json()?;
    let path = ai_provider_settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(&path, json).map_err(|error| error.to_string())
}

pub fn load_local_operations_memory() -> Result<LocalOperationsMemory, String> {
    load_local_operations_memory_from_path(local_operations_memory_path())
}

pub fn save_local_operations_memory(memory: &LocalOperationsMemory) -> Result<(), String> {
    save_local_operations_memory_to_path(local_operations_memory_path(), memory)
}

fn load_local_operations_memory_from_path(
    path: std::path::PathBuf,
) -> Result<LocalOperationsMemory, String> {
    match std::fs::read_to_string(&path) {
        Ok(json) => LocalOperationsMemory::from_json(&json),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(LocalOperationsMemory::default())
        }
        Err(error) => Err(error.to_string()),
    }
}

fn save_local_operations_memory_to_path(
    path: std::path::PathBuf,
    memory: &LocalOperationsMemory,
) -> Result<(), String> {
    let json = memory.to_storage_json()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(&path, json).map_err(|error| error.to_string())
}

pub fn protect_secret(secret: &str) -> Result<String, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: secret.len() as u32,
        pbData: secret.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Windows DPAPI encryption failed".to_string());
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let encoded = hex_encode(bytes);
    unsafe {
        LocalFree(output.pbData as *mut std::ffi::c_void);
    }
    Ok(encoded)
}

pub fn unprotect_secret(encoded: &str) -> Result<String, String> {
    let mut bytes = hex_decode(encoded)?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Windows DPAPI decryption failed".to_string());
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let secret = String::from_utf8(bytes.to_vec()).map_err(|error| error.to_string());
    unsafe {
        LocalFree(output.pbData as *mut std::ffi::c_void);
    }
    secret
}

fn ai_provider_settings_path() -> std::path::PathBuf {
    app_data_dir().join("ai-settings.json")
}

fn local_operations_memory_path() -> std::path::PathBuf {
    app_data_dir().join("local-operations-memory.json")
}

fn app_data_dir() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AI Operations Assistant")
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

fn hex_decode(value: &str) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("Encrypted value has invalid hex length".to_string());
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let high = hex_value(pair[0])?;
        let low = hex_value(pair[1])?;
        bytes.push((high << 4) | low);
    }
    Ok(bytes)
}

fn hex_value(value: u8) -> Result<u8, String> {
    match value {
        b'0'..=b'9' => Ok(value - b'0'),
        b'a'..=b'f' => Ok(value - b'a' + 10),
        b'A'..=b'F' => Ok(value - b'A' + 10),
        _ => Err("Encrypted value contains non-hex data".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_operations_assistant::{RecentConnection, RecentConnectionInput};

    fn unique_temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "{name}-{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock should be valid")
                .as_nanos()
        ))
    }

    #[test]
    fn local_operations_memory_round_trips_without_secret_fields() {
        let path = unique_temp_path("ai-ops-memory-test");
        let mut memory = LocalOperationsMemory::default();
        memory.record_recent_connection(RecentConnectionInput {
            name: "生产网关".to_string(),
            host: "10.0.0.12".to_string(),
            port: 22,
            username: "root".to_string(),
            password: "secret-password".to_string(),
            protected_password: None,
            key_path: "C:/Users/me/.ssh/id_rsa".to_string(),
            proxy_jump: "jump@10.0.0.1:22".to_string(),
            connected_at: "2026-06-16T02:10:00Z".to_string(),
        });

        save_local_operations_memory_to_path(path.clone(), &memory)
            .expect("memory should save");
        let json = std::fs::read_to_string(&path).expect("memory file should exist");
        assert!(!json.contains("secret-password"));
        assert!(!json.contains("id_rsa"));
        assert!(!json.contains("jump@10.0.0.1"));

        let loaded =
            load_local_operations_memory_from_path(path.clone()).expect("memory should load");
        assert_eq!(
            loaded.recent_connections,
            vec![RecentConnection {
                name: "生产网关".to_string(),
                host: "10.0.0.12".to_string(),
                port: 22,
                username: "root".to_string(),
                password: String::new(),
                protected_password: None,
                last_connected_at: "2026-06-16T02:10:00Z".to_string(),
            }]
        );

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missing_local_operations_memory_loads_empty() {
        let loaded = load_local_operations_memory_from_path(unique_temp_path("missing-memory"))
            .expect("missing memory should be empty");

        assert!(loaded.recent_connections.is_empty());
    }
}
