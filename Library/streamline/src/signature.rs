// NVIDIA's check of a Streamline DLL's signatures, which NVIDIA asks
// programs to make before they load sl.interposer.dll, as
// sl::security::verifyEmbeddedSignature in the SDK's include/sl_security.h
// does (MIT):
//
// 1. Windows' WinVerifyTrust checks the DLL's signature, without revocation
//    checks, as its index 0, under the operating system's current strong
//    signature policy, and counts its secondary signatures.
// 2. There must be one, NVIDIA's own, which is nested in the first
//    signature's unauthenticated attributes, and its signer's certificate
//    must have the RSA public key that NVIDIA signs Streamline with.
//
// sl.interposer.dll then checks each plugin's the same way as it loads them.

use core::ffi::c_void;
use std::path::Path;

use windows_api_raw::*;
use windows_core::{GUID, PCSTR, PCWSTR, PSTR};

// WINTRUST_ACTION_GENERIC_VERIFY_V2, from SoftPub.h, which isn't in the
// metadata that the bindings come from.
const GENERIC_VERIFY_V2: GUID = GUID::from_values(0x00aa_c56b, 0xcd44, 0x11d0, [0x8c, 0xc2, 0x00, 0xc0, 0x4f, 0xc2, 0x95, 0xee]);

// szOID_CERT_STRONG_SIGN_OS_CURRENT, from wincrypt.h.
const STRONG_SIGN_OS_CURRENT: &[u8] = b"1.3.6.1.4.1.311.72.1.1\0";

// szOID_NESTED_SIGNATURE: an Authenticode signature nested in another.
const NESTED_SIGNATURE: &[u8] = b"1.3.6.1.4.1.311.2.4.1";

// The RSA public key, as a CNG BCRYPT_RSAKEY_BLOB, of the certificate that
// NVIDIA's nested signature on Streamline's DLLs is made with, from
// isSignedByNVIDIA in sl_security.h.
const STREAMLINE_PUBLIC_KEY: [u8; 411] = [
    0x52, 0x53, 0x41, 0x31, 0x00, 0x0c, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0xc1,
    0x8e, 0x40, 0xc3, 0xf5, 0xa7, 0x01, 0x9a, 0x37, 0x6b, 0x47, 0xa8, 0x58, 0xe8, 0xbe, 0xe3, 0x55, 0x0a, 0xee, 0x0f, 0x0d, 0x32, 0xaa, 0x12, 0xf9, 0x56, 0x7f, 0x5d, 0xfd,
    0x82, 0x09, 0x33, 0x21, 0x42, 0xf2, 0xe8, 0x74, 0x98, 0x51, 0xb3, 0x88, 0x74, 0xcd, 0x00, 0x6e, 0xb1, 0x08, 0x10, 0x4b, 0xf1, 0xda, 0xd6, 0x97, 0x87, 0xd4, 0x9c, 0xb1,
    0x13, 0xa8, 0xa2, 0x86, 0x15, 0x0e, 0xc1, 0xa5, 0x9c, 0xe5, 0x90, 0x9b, 0xbe, 0x69, 0xdc, 0x6a, 0x82, 0xbe, 0xb4, 0x4b, 0x4b, 0xfa, 0x95, 0x8e, 0xc1, 0xfc, 0x2b, 0x61,
    0x95, 0xd1, 0x91, 0xed, 0xeb, 0x87, 0xe7, 0x09, 0x84, 0x05, 0x41, 0x03, 0xb0, 0x2d, 0xd4, 0x39, 0x7f, 0x62, 0x06, 0x56, 0x33, 0x93, 0x7e, 0x77, 0x54, 0x06, 0x77, 0x2b,
    0x75, 0x05, 0xbc, 0xeb, 0x98, 0xea, 0xc0, 0xa2, 0xca, 0x98, 0x86, 0x0f, 0x10, 0x65, 0xde, 0x19, 0x2c, 0xa6, 0x1e, 0x93, 0xb0, 0x92, 0x5d, 0x5f, 0x5b, 0x6f, 0x79, 0x6d,
    0x2c, 0x76, 0xa6, 0x67, 0x50, 0xaa, 0x8f, 0xc2, 0x4c, 0xf1, 0x08, 0xf7, 0xc0, 0x27, 0x29, 0xf0, 0x68, 0xf4, 0x64, 0x00, 0x1c, 0xb6, 0x28, 0x1e, 0x25, 0xb8, 0xf3, 0x8a,
    0xd1, 0x6e, 0x65, 0xa3, 0x61, 0x9d, 0xf8, 0xca, 0x4a, 0x41, 0x60, 0x80, 0x62, 0xdf, 0x41, 0xa4, 0x8b, 0xdc, 0x97, 0xee, 0xeb, 0x64, 0x6f, 0xe4, 0x8f, 0x4b, 0xdf, 0x24,
    0x01, 0x80, 0xd9, 0xb4, 0x0a, 0xec, 0x0d, 0x3e, 0xb7, 0x76, 0xba, 0xe9, 0xe7, 0xde, 0x07, 0xdd, 0x30, 0xc8, 0x4a, 0x14, 0x79, 0xec, 0x15, 0xed, 0x5c, 0xc6, 0xcc, 0xd4,
    0xe6, 0x06, 0x3c, 0x42, 0x92, 0x10, 0xf7, 0x7c, 0x80, 0x1e, 0x78, 0xd3, 0xb4, 0x9f, 0xc2, 0x3b, 0xa8, 0x7b, 0xa0, 0xe3, 0x0c, 0xd9, 0xad, 0x2e, 0x09, 0x72, 0xe2, 0x8f,
    0x54, 0x28, 0x87, 0x3c, 0xba, 0x7c, 0x97, 0x80, 0xdc, 0x09, 0xb5, 0x12, 0x34, 0x78, 0x9a, 0x26, 0xd0, 0xa3, 0xa7, 0xa7, 0x1b, 0x25, 0x19, 0xe5, 0x6e, 0xbe, 0xd7, 0x5a,
    0x91, 0x32, 0xc4, 0xa9, 0x2f, 0xcc, 0xd5, 0x82, 0x4b, 0x5b, 0x9f, 0xad, 0xf3, 0x2f, 0xed, 0x4f, 0x33, 0xe1, 0x50, 0x33, 0xd6, 0x90, 0x79, 0x22, 0xe5, 0x1c, 0xc7, 0x35,
    0xe7, 0x58, 0xe6, 0xb4, 0x8b, 0xc4, 0x28, 0x20, 0xec, 0xca, 0x70, 0xbb, 0x02, 0x1b, 0x48, 0xd8, 0x84, 0x51, 0x24, 0x33, 0x2a, 0x08, 0xb1, 0x15, 0x4e, 0xbc, 0x88, 0xa5,
    0xe1, 0x37, 0x76, 0x70, 0xe6, 0xdf, 0x3f, 0x73, 0xfd, 0x0d, 0x8a, 0xd9, 0x0d, 0xa5, 0x35, 0xb2, 0xb4, 0x01, 0x42, 0x96, 0xc4, 0xaa, 0x1c, 0xeb, 0x68, 0x62, 0x36, 0xbf,
    0xef, 0x5e, 0x2a, 0x3d, 0x18, 0x91, 0x8b, 0x92, 0x0a, 0x1e, 0xce, 0x98, 0x5b, 0x7b, 0x64, 0x42, 0x09, 0xb0, 0x1d,
];

const ENCODING: u32 = (X509_ASN_ENCODING | PKCS_7_ASN_ENCODING) as u32;

// The file's path as a null-terminated wide string, which must be absolute:
// WinVerifyTrust takes no relative paths.
pub fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect()
}

// Checks the DLL's signatures as NVIDIA asks, or says what's wrong.
pub fn verify(path: &Path) -> Result<(), String> {
    let wide = wide_path(path);
    let shown = path.display();
    let secondary = windows_check(&wide).map_err(|status| format!("Windows doesn't trust the signature of {shown}: WinVerifyTrust said 0x{:08x}.", status as u32))?;
    if secondary != 1 {
        return Err(format!("{shown} has {secondary} secondary signatures, not NVIDIA's one."));
    }
    if !signed_by_nvidia(&wide) {
        return Err(format!("{shown}'s secondary signature isn't NVIDIA's Streamline signature."));
    }
    Ok(())
}

// WinVerifyTrust's check of the first signature: Ok with the number of
// secondary signatures, or WinVerifyTrust's status.
fn windows_check(wide: &[u16]) -> Result<u32, i32> {
    unsafe {
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(wide.as_ptr()),
            ..Default::default()
        };
        let mut policy = CERT_STRONG_SIGN_PARA {
            cbSize: size_of::<CERT_STRONG_SIGN_PARA>() as u32,
            dwInfoChoice: CERT_STRONG_SIGN_OID_INFO_CHOICE as u32,
            Anonymous: CERT_STRONG_SIGN_PARA_0 { pszOID: PSTR(STRONG_SIGN_OS_CURRENT.as_ptr() as *mut u8) },
        };
        let mut settings = WINTRUST_SIGNATURE_SETTINGS {
            cbStruct: size_of::<WINTRUST_SIGNATURE_SETTINGS>() as u32,
            dwIndex: 0,
            dwFlags: (WSS_GET_SECONDARY_SIG_COUNT | WSS_VERIFY_SPECIFIC) as u32,
            cSecondarySigs: 0,
            dwVerifiedSigIndex: 0,
            pCryptoPolicy: &mut policy,
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE as u32,
            fdwRevocationChecks: WTD_REVOKE_NONE as u32,
            dwUnionChoice: WTD_CHOICE_FILE as u32,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY as u32,
            pSignatureSettings: &mut settings,
            ..Default::default()
        };
        let mut action = GENERIC_VERIFY_V2;
        let status = WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut WINTRUST_DATA as *mut c_void);
        let secondary = settings.cSecondarySigs;
        // What the check kept, which a call to close lets go of.
        data.dwStateAction = WTD_STATEACTION_CLOSE as u32;
        WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut WINTRUST_DATA as *mut c_void);
        if status == 0 { Ok(secondary) } else { Err(status) }
    }
}

// A signed message's first signer, which CryptMsgGetParam copies into a
// buffer whose size it says first.
fn signer_info(message: HCRYPTMSG) -> Option<Vec<u64>> {
    unsafe {
        let mut size = 0u32;
        if !CryptMsgGetParam(message, CMSG_SIGNER_INFO_PARAM as u32, 0, None, &mut size).as_bool() || size == 0 {
            return None;
        }
        // u64s, so that the CMSG_SIGNER_INFO at its start is aligned.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        CryptMsgGetParam(message, CMSG_SIGNER_INFO_PARAM as u32, 0, Some(buffer.as_mut_ptr() as *mut c_void), &mut size)
            .as_bool()
            .then_some(buffer)
    }
}

// Whether the file's nested signature is NVIDIA's: its signer's certificate
// has Streamline's public key. As isSignedByNVIDIA in sl_security.h, it
// checks the first nested signature only.
fn signed_by_nvidia(wide: &[u16]) -> bool {
    unsafe {
        let mut store = HCERTSTORE::default();
        let mut message = HCRYPTMSG::default();
        let found = CryptQueryObject(
            CERT_QUERY_OBJECT_FILE as u32,
            wide.as_ptr() as *const c_void,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED as u32,
            CERT_QUERY_FORMAT_FLAG_BINARY as u32,
            0,
            None,
            None,
            None,
            Some(&mut store),
            Some(&mut message),
            core::ptr::null_mut(),
        );
        if !found.as_bool() {
            return false;
        }
        let signed = signer_info(message).is_some_and(|buffer| {
            let signer = &*(buffer.as_ptr() as *const CMSG_SIGNER_INFO);
            let attributes = std::slice::from_raw_parts(signer.UnauthAttrs.rgAttr, signer.UnauthAttrs.cAttr as usize);
            attributes
                .iter()
                .find(|attribute| !attribute.pszObjId.is_null() && PCSTR(attribute.pszObjId.0).as_bytes() == NESTED_SIGNATURE)
                .is_some_and(|attribute| attribute.cValue > 0 && nested_signer_has_streamline_key(&*attribute.rgValue))
        });
        let _ = CryptMsgClose(Some(message));
        let _ = CertCloseStore(Some(store), CERT_CLOSE_STORE_FORCE_FLAG as u32);
        signed
    }
}

// Whether the nested signature, a PKCS #7 message, was signed with a
// certificate in it whose public key is Streamline's.
unsafe fn nested_signer_has_streamline_key(nested: &CRYPT_INTEGER_BLOB) -> bool {
    unsafe {
        let bytes = std::slice::from_raw_parts(nested.pbData, nested.cbData as usize);
        let message = CryptMsgOpenToDecode(ENCODING, 0, 0, None, None, None);
        if message.0.is_null() {
            return false;
        }
        let signer = if CryptMsgUpdate(message, Some(bytes), true).as_bool() { signer_info(message) } else { None };
        let _ = CryptMsgClose(Some(message));
        let Some(buffer) = signer else {
            return false;
        };
        let signer = &*(buffer.as_ptr() as *const CMSG_SIGNER_INFO);
        let store = CertOpenStore(CERT_STORE_PROV_PKCS7, ENCODING, None, 0, Some(nested as *const CRYPT_INTEGER_BLOB as *const c_void));
        if store.0.is_null() {
            return false;
        }
        let wanted = CERT_INFO {
            Issuer: signer.Issuer,
            SerialNumber: signer.SerialNumber,
            ..Default::default()
        };
        let certificate = CertFindCertificateInStore(store, ENCODING, 0, CERT_FIND_SUBJECT_CERT as u32, Some(&wanted as *const CERT_INFO as *const c_void), None);
        let mut matches = false;
        if !certificate.is_null() {
            let key = &(*(*certificate).pCertInfo).SubjectPublicKeyInfo.PublicKey;
            let mut decoded: *mut u8 = core::ptr::null_mut();
            let mut length = 0u32;
            if CryptDecodeObjectEx(
                ENCODING,
                CNG_RSA_PUBLIC_KEY_BLOB,
                std::slice::from_raw_parts(key.pbData, key.cbData as usize),
                CRYPT_DECODE_ALLOC_FLAG as u32,
                None,
                Some(&mut decoded as *mut *mut u8 as *mut c_void),
                &mut length,
            )
            .as_bool()
            {
                matches = std::slice::from_raw_parts(decoded, length as usize) == STREAMLINE_PUBLIC_KEY;
                let _ = LocalFree(HANDLE(decoded as *mut c_void));
            }
            let _ = CertFreeCertificateContext(Some(certificate));
        }
        let _ = CertCloseStore(Some(store), CERT_CLOSE_STORE_FORCE_FLAG as u32);
        matches
    }
}
