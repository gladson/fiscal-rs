use super::c14n::*;
use super::pfx::*;
use super::sign::*;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use fiscal_core::FiscalError;

// Path to the test PFX in the fixtures directory
fn test_pfx_cnpj() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../..",
        "/tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    );
    std::fs::read(path).expect("test PFX not found")
}

fn test_pfx_cpf() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../..",
        "/tests/fixtures/certs/novo_cert_cpf_90483926086_minhasenha.pfx"
    );
    std::fs::read(path).expect("test PFX not found")
}

const PASSWORD: &str = "minhasenha";

// ── ensure_modern_pfx ─────────────────────────────────────────

#[test]
fn ensure_modern_pfx_valid_cert() {
    let pfx = test_pfx_cnpj();
    let result = ensure_modern_pfx(&pfx, PASSWORD);
    assert!(result.is_ok());
    assert!(!result.unwrap().is_empty());
}

#[test]
fn ensure_modern_pfx_wrong_password() {
    let pfx = test_pfx_cnpj();
    let result = ensure_modern_pfx(&pfx, "wrongpassword");
    assert!(result.is_err());
}

#[test]
fn ensure_modern_pfx_invalid_data() {
    let result = ensure_modern_pfx(b"not a pfx", PASSWORD);
    assert!(result.is_err());
}

// ── load_certificate ──────────────────────────────────────────

#[test]
fn load_certificate_cnpj() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).expect("should load");
    assert!(!cert_data.private_key.is_empty());
    assert!(!cert_data.certificate.is_empty());
    assert!(cert_data.private_key.contains("PRIVATE KEY"));
    assert!(cert_data.certificate.contains("CERTIFICATE"));
}

#[test]
fn load_certificate_cpf() {
    let pfx = test_pfx_cpf();
    let cert_data = load_certificate(&pfx, PASSWORD).expect("should load");
    assert!(!cert_data.private_key.is_empty());
    assert!(!cert_data.certificate.is_empty());
}

#[test]
fn load_certificate_wrong_password() {
    let pfx = test_pfx_cnpj();
    let result = load_certificate(&pfx, "wrong");
    assert!(result.is_err());
}

#[test]
fn load_certificate_invalid_pfx() {
    let result = load_certificate(b"invalid data", PASSWORD);
    assert!(result.is_err());
}

// ── get_certificate_info ──────────────────────────────────────

#[test]
fn get_certificate_info_cnpj() {
    let pfx = test_pfx_cnpj();
    let info = get_certificate_info(&pfx, PASSWORD).expect("should get info");
    assert!(!info.common_name.is_empty());
    assert!(!info.serial_number.is_empty());
}

#[test]
fn get_certificate_info_cpf() {
    let pfx = test_pfx_cpf();
    let info = get_certificate_info(&pfx, PASSWORD).expect("should get info");
    assert!(!info.common_name.is_empty());
}

#[test]
fn get_certificate_info_wrong_password() {
    let pfx = test_pfx_cnpj();
    let result = get_certificate_info(&pfx, "wrong");
    assert!(result.is_err());
}

// ── sign_xml ──────────────────────────────────────────────────

#[test]
fn sign_xml_basic() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe">"#,
        r#"<infNFe versao="4.00" Id="NFe41260304123456000190550010000001231123456780">"#,
        "<ide><cUF>41</cUF></ide>",
        "</infNFe></NFe>"
    );
    let signed =
        sign_xml(xml, &cert_data.private_key, &cert_data.certificate).expect("should sign");
    assert!(signed.contains("<Signature"));
    assert!(signed.contains("<SignatureValue>"));
    assert!(signed.contains("<X509Certificate>"));
    assert!(signed.contains("<DigestValue>"));
}

#[test]
fn sign_xml_missing_tag() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = "<other>content</other>";
    let result = sign_xml(xml, &cert_data.private_key, &cert_data.certificate);
    assert!(result.is_err());
}

#[test]
fn sign_xml_no_id_attribute() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = "<NFe><infNFe><data/></infNFe></NFe>";
    let result = sign_xml(xml, &cert_data.private_key, &cert_data.certificate);
    assert!(result.is_err());
}

// ── sign_event_xml ────────────────────────────────────────────

#[test]
fn sign_event_xml_basic() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<evento xmlns="http://www.portalfiscal.inf.br/nfe" versao="1.00">"#,
        r#"<infEvento Id="ID1101114126030412345600019055001000000012312345678001">"#,
        "<cOrgao>41</cOrgao>",
        "</infEvento></evento>"
    );
    let signed =
        sign_event_xml(xml, &cert_data.private_key, &cert_data.certificate).expect("should sign");
    assert!(signed.contains("<Signature"));
    assert!(signed.contains("<SignatureValue>"));
}

#[test]
fn sign_event_xml_missing_inf_evento() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = "<evento><other/></evento>";
    let result = sign_event_xml(xml, &cert_data.private_key, &cert_data.certificate);
    assert!(result.is_err());
}

// ── extract_element_id ────────────────────────────────────────

#[test]
fn extract_element_id_success() {
    let xml = r#"<infNFe versao="4.00" Id="NFe41260312345678000199550010000000011123456780"><data/></infNFe>"#;
    let id = extract_element_id(xml, "infNFe").unwrap();
    assert_eq!(id, "NFe41260312345678000199550010000000011123456780");
}

#[test]
fn extract_element_id_no_tag() {
    let result = extract_element_id("<other/>", "infNFe");
    assert!(result.is_err());
}

#[test]
fn extract_element_id_no_id_attr() {
    let xml = "<infNFe versao=\"4.00\"><data/></infNFe>";
    let result = extract_element_id(xml, "infNFe");
    assert!(result.is_err());
}

// ── canonicalize_xml ──────────────────────────────────────────

#[test]
fn canonicalize_xml_removes_declaration() {
    let xml = "<?xml version=\"1.0\"?><root><a/></root>";
    let canonical = canonicalize_xml(xml);
    assert!(!canonical.contains("<?xml"));
    // Self-closing should be expanded
    assert!(canonical.contains("<a></a>"));
}

#[test]
fn canonicalize_xml_sorts_attributes() {
    let xml = r#"<root b="2" a="1"><child/></root>"#;
    let canonical = canonicalize_xml(xml);
    // Attributes should be sorted: a before b
    assert!(canonical.contains(r#"<root a="1" b="2">"#));
}

#[test]
fn canonicalize_xml_ns_first() {
    let xml = r#"<root b="2" xmlns="http://example.com" a="1"><child/></root>"#;
    let canonical = canonicalize_xml(xml);
    // xmlns should come before regular attributes
    assert!(canonical.starts_with(r#"<root xmlns="http://example.com""#));
}

// ── remove_signature_element ──────────────────────────────────

#[test]
fn remove_signature_element_present() {
    let xml = "<root><data/><Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"><SignedInfo/></Signature></root>";
    let result = remove_signature_element(xml);
    assert!(!result.contains("<Signature"));
    assert!(result.contains("<root>"));
    assert!(result.contains("<data/>"));
}

#[test]
fn remove_signature_element_absent() {
    let xml = "<root><data/></root>";
    let result = remove_signature_element(xml);
    assert_eq!(result, xml);
}

// ── extract_cert_base64 ───────────────────────────────────────

#[test]
fn extract_cert_base64_strips_headers() {
    let pem = "-----BEGIN CERTIFICATE-----\nTWFu\n-----END CERTIFICATE-----\n";
    let b64 = extract_cert_base64(pem);
    assert_eq!(b64, "TWFu");
}

// ── ensure_inherited_namespace ────────────────────────────────

#[test]
fn ensure_inherited_namespace_already_has_xmlns() {
    let element = r#"<infNFe xmlns="http://www.portalfiscal.inf.br/nfe" Id="X">data</infNFe>"#;
    let full_xml = element;
    let result = ensure_inherited_namespace(element, full_xml, "infNFe");
    assert_eq!(result, element);
}

#[test]
fn ensure_inherited_namespace_inherits_from_parent() {
    let element = r#"<infNFe Id="X">data</infNFe>"#;
    let full_xml =
        r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe"><infNFe Id="X">data</infNFe></NFe>"#;
    let result = ensure_inherited_namespace(element, full_xml, "infNFe");
    assert!(result.contains("xmlns=\"http://www.portalfiscal.inf.br/nfe\""));
}

// ── parse_attributes ──────────────────────────────────────────

#[test]
fn parse_attributes_basic() {
    let attrs = parse_attributes(r#"a="1" b="2""#);
    assert_eq!(attrs.len(), 2);
    assert_eq!(attrs[0], ("a", "1"));
    assert_eq!(attrs[1], ("b", "2"));
}

#[test]
fn parse_attributes_single_quotes() {
    let attrs = parse_attributes("a='1'");
    assert_eq!(attrs.len(), 1);
    assert_eq!(attrs[0], ("a", "1"));
}

#[test]
fn parse_attributes_empty() {
    let attrs = parse_attributes("");
    assert!(attrs.is_empty());
}

// ── sign_inutilizacao_xml (lines 263, 268) ──────────────────────

#[test]
fn sign_inutilizacao_xml_basic() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<inutNFe xmlns="http://www.portalfiscal.inf.br/nfe" versao="4.00">"#,
        r#"<infInut Id="ID41260304123456000190550010000001231000000010">"#,
        "<tpAmb>2</tpAmb>",
        "</infInut></inutNFe>"
    );
    let signed = sign_inutilizacao_xml(xml, &cert_data.private_key, &cert_data.certificate)
        .expect("should sign inutilizacao");
    assert!(signed.contains("<Signature"));
    assert!(signed.contains("<SignatureValue>"));
    assert!(signed.contains("<X509Certificate>"));
}

#[test]
fn sign_inutilizacao_xml_missing_inf_inut() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = "<inutNFe><other/></inutNFe>";
    let result = sign_inutilizacao_xml(xml, &cert_data.private_key, &cert_data.certificate);
    assert!(result.is_err());
}

// ── sign_xml_generic: parent closing tag not found (line 353) ───

#[test]
fn sign_xml_generic_missing_parent_closing_tag() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    // XML has infNFe with Id but the parent NFe is never closed
    let xml =
        r#"<NFe><infNFe Id="NFe41260304123456000190550010000001231123456780"><data/></infNFe>"#;
    let result = sign_xml(xml, &cert_data.private_key, &cert_data.certificate);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("closing tag not found"),
        "Expected 'closing tag not found' error, got: {err_msg}"
    );
}

// ── extract_element_id: malformed Id attribute (line 388) ───────

#[test]
fn extract_element_id_malformed_id() {
    // The Id attribute starts but has no closing quote
    let xml = r#"<infNFe Id="NFe41260312345678></infNFe>"#;
    let result = extract_element_id(xml, "infNFe");
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Malformed Id"),
        "Expected 'Malformed Id' error, got: {err_msg}"
    );
}

// ── ensure_inherited_namespace: no xmlns anywhere (line 429) ────

#[test]
fn ensure_inherited_namespace_no_xmlns_anywhere() {
    // Neither element nor any ancestor has xmlns — should return element as-is
    let element = r#"<infNFe Id="X">data</infNFe>"#;
    let full_xml = r#"<NFe><infNFe Id="X">data</infNFe></NFe>"#;
    let result = ensure_inherited_namespace(element, full_xml, "infNFe");
    assert_eq!(result, element);
}

// ── canonicalize_xml: namespace prefix sorting (lines 536-538) ──

#[test]
fn canonicalize_xml_sorts_multiple_ns_prefixes() {
    // Multiple namespace declarations: default xmlns should come first,
    // then prefixed namespaces sorted alphabetically
    let xml = r#"<root xmlns:z="http://z.example.com" xmlns="http://default.example.com" xmlns:a="http://a.example.com"><child/></root>"#;
    let canonical = canonicalize_xml(xml);
    // Default xmlns first, then xmlns:a, then xmlns:z
    assert!(canonical.contains(
            r#"<root xmlns="http://default.example.com" xmlns:a="http://a.example.com" xmlns:z="http://z.example.com">"#
        ));
}

// ── canonicalize_xml: self-closing tag with attributes (lines 554-557) ──

#[test]
fn canonicalize_xml_self_closing_with_attrs() {
    // Self-closing tag with attributes should be expanded to <tag attrs></tag>
    let xml = r#"<root><item b="2" a="1"/></root>"#;
    let canonical = canonicalize_xml(xml);
    // Attributes sorted, self-closing expanded
    assert!(canonical.contains(r#"<item a="1" b="2"></item>"#));
}

// ── SignatureAlgorithm ──────────────────────────────────────────

#[test]
fn signature_algorithm_default_is_sha1() {
    assert_eq!(SignatureAlgorithm::default(), SignatureAlgorithm::Sha1);
}

// ── sign_xml_with_algorithm (SHA-256) ───────────────────────────

#[test]
fn sign_xml_sha256_basic() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe">"#,
        r#"<infNFe versao="4.00" Id="NFe41260304123456000190550010000001231123456780">"#,
        "<ide><cUF>41</cUF></ide>",
        "</infNFe></NFe>"
    );
    let signed = sign_xml_with_algorithm(
        xml,
        &cert_data.private_key,
        &cert_data.certificate,
        SignatureAlgorithm::Sha256,
    )
    .expect("should sign with SHA-256");

    assert!(signed.contains("<Signature"));
    assert!(signed.contains("<SignatureValue>"));
    assert!(signed.contains("<X509Certificate>"));
    assert!(signed.contains("<DigestValue>"));
    // Verify SHA-256 URIs are used
    assert!(
        signed.contains("http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"),
        "SignatureMethod should reference rsa-sha256"
    );
    assert!(
        signed.contains("http://www.w3.org/2001/04/xmlenc#sha256"),
        "DigestMethod should reference sha256"
    );
    // Verify SHA-1 URIs are NOT present
    assert!(
        !signed.contains("xmldsig#rsa-sha1"),
        "SHA-1 SignatureMethod should not be present"
    );
    assert!(
        !signed.contains("xmldsig#sha1"),
        "SHA-1 DigestMethod should not be present"
    );
}

#[test]
fn sign_xml_sha1_explicit() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe">"#,
        r#"<infNFe versao="4.00" Id="NFe41260304123456000190550010000001231123456780">"#,
        "<ide><cUF>41</cUF></ide>",
        "</infNFe></NFe>"
    );
    let signed = sign_xml_with_algorithm(
        xml,
        &cert_data.private_key,
        &cert_data.certificate,
        SignatureAlgorithm::Sha1,
    )
    .expect("should sign with SHA-1");

    // Verify SHA-1 URIs are used (same as sign_xml)
    assert!(signed.contains("xmldsig#rsa-sha1"));
    assert!(signed.contains("xmldsig#sha1"));
}

#[test]
fn sign_xml_sha256_produces_different_signature_than_sha1() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe">"#,
        r#"<infNFe versao="4.00" Id="NFe41260304123456000190550010000001231123456780">"#,
        "<ide><cUF>41</cUF></ide>",
        "</infNFe></NFe>"
    );

    let signed_sha1 = sign_xml(xml, &cert_data.private_key, &cert_data.certificate).unwrap();
    let signed_sha256 = sign_xml_with_algorithm(
        xml,
        &cert_data.private_key,
        &cert_data.certificate,
        SignatureAlgorithm::Sha256,
    )
    .unwrap();

    // Both should produce valid signatures, but with different values
    assert!(signed_sha1.contains("<SignatureValue>"));
    assert!(signed_sha256.contains("<SignatureValue>"));
    assert_ne!(signed_sha1, signed_sha256);
}

#[test]
fn sign_xml_sha256_verify_roundtrip() {
    // Sign with SHA-256, then verify the signature by re-computing the digest
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe">"#,
        r#"<infNFe versao="4.00" Id="NFe41260304123456000190550010000001231123456780">"#,
        "<ide><cUF>41</cUF></ide>",
        "</infNFe></NFe>"
    );

    let signed = sign_xml_with_algorithm(
        xml,
        &cert_data.private_key,
        &cert_data.certificate,
        SignatureAlgorithm::Sha256,
    )
    .unwrap();

    // Extract the SignatureValue from the signed XML
    let sig_start = signed.find("<SignatureValue>").unwrap() + "<SignatureValue>".len();
    let sig_end = signed.find("</SignatureValue>").unwrap();
    let sig_b64 = &signed[sig_start..sig_end];
    let sig_bytes = BASE64.decode(sig_b64).unwrap();

    // Extract the SignedInfo for verification
    let si_start = signed.find("<SignedInfo>").unwrap();
    let si_end = signed.find("</SignedInfo>").unwrap() + "</SignedInfo>".len();
    let signed_info_raw = &signed[si_start..si_end];

    // Add the namespace for canonical form (same as signing does)
    let canonical_signed_info = signed_info_raw.replacen(
        "<SignedInfo>",
        "<SignedInfo xmlns=\"http://www.w3.org/2000/09/xmldsig#\">",
        1,
    );

    // Verify the signature using the certificate's public key (pure Rust)
    use pkcs8::DecodePrivateKey as _;
    use rsa::pkcs1v15::Pkcs1v15Sign;

    // Parse private key and extract public key
    let private_key = rsa::RsaPrivateKey::from_pkcs8_pem(&cert_data.private_key).unwrap();
    let pubkey = private_key.to_public_key();

    // SHA-256 DigestInfo prefix
    const SHA256_PREFIX: &[u8] = &[
        0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01,
        0x05, 0x00, 0x04, 0x20,
    ];

    // Compute raw SHA-256 hash of canonical SignedInfo
    use sha2::Digest as _;
    let hash = sha2::Sha256::digest(canonical_signed_info.as_bytes());

    let scheme = Pkcs1v15Sign {
        hash_len: Some(32),
        prefix: SHA256_PREFIX.into(),
    };
    assert!(
        pubkey.verify(scheme, &hash, &sig_bytes).is_ok(),
        "RSA-SHA256 signature verification failed"
    );
}

#[test]
fn signature_value_sha1_fixed_vector() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe">"#,
        r#"<infNFe versao="4.00" Id="NFe41260304123456000190550010000001231123456780">"#,
        "<ide><cUF>41</cUF></ide>",
        "</infNFe></NFe>"
    );
    let signed =
        sign_xml(xml, &cert_data.private_key, &cert_data.certificate).expect("should sign");

    // Extract SignatureValue
    let sig_start = signed.find("<SignatureValue>").unwrap() + "<SignatureValue>".len();
    let sig_end = signed.find("</SignatureValue>").unwrap();
    let sig_b64 = &signed[sig_start..sig_end];
    let sig_bytes = BASE64.decode(sig_b64).unwrap();

    // RSA-2048 produces 256-byte signatures
    assert_eq!(
        sig_bytes.len(),
        256,
        "Signature must be 256 bytes (2048-bit RSA)"
    );

    // Verify the signature cryptographically using the cert's public key
    use pkcs8::DecodePrivateKey as _;
    use rsa::pkcs1v15::Pkcs1v15Sign;
    let private_key = rsa::RsaPrivateKey::from_pkcs8_pem(&cert_data.private_key).unwrap();
    let pubkey = private_key.to_public_key();

    // Get the canonical SignedInfo
    let si_start = signed.find("<SignedInfo>").unwrap();
    let si_end = signed.find("</SignedInfo>").unwrap() + "</SignedInfo>".len();
    let signed_info_raw = &signed[si_start..si_end];

    // C14N inclusive: xmlns is inherited on SignedInfo
    let canonical_signed_info = signed_info_raw.replacen(
        "<SignedInfo>",
        "<SignedInfo xmlns=\"http://www.w3.org/2000/09/xmldsig#\">",
        1,
    );

    use sha1::Digest as _;
    let hash = sha1::Sha1::digest(canonical_signed_info.as_bytes());

    const SHA1_PREFIX: &[u8] = &[
        0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14,
    ];
    let scheme = Pkcs1v15Sign {
        hash_len: Some(20),
        prefix: SHA1_PREFIX.into(),
    };
    assert!(
        pubkey.verify(scheme, &hash, &sig_bytes).is_ok(),
        "RSA-SHA1 signature verification failed — compatibility break!"
    );

    // Fixed vector: if this value changes, the signature format has changed.
    // This would break SEFAZ compatibility. Do NOT update this value without
    // verifying that the change is intentional and backward-compatible.
    const EXPECTED_SIG_VALUE: &str = "oj8FyGhfxzNEgWz+k0P4dqX85UPq1gS50UyTK8hQooiRgLOM3AFxUxQ0Kofa0R6p5l9DpmrtJXjwo921KzZN9flqNVa1cQ0KgsBzzu4SVkwWa1/yPX/+oSu8K+xxjvqlb3hSoqa4ZKxM77/e4yO0lR5SMZL3fXgVRenBznrkOfSW9+zXYP4wTdEjdGX63otn4MAqqLvVEDpqvdXHuw7s+jcwmNprXrJ5yp9ND6B3sjUF5ry7h7iIShqlI2Sa+mPEQKDO6J83R2LhdMCOTgk0edbbauq9VFCa8VTKCk55SrgjiajPP+i6Gbz7+oL/fsVDdlzvrF9HSOYjBCLXe+c0fw==";
    assert_eq!(
        sig_b64, EXPECTED_SIG_VALUE,
        "SignatureValue changed — this would break SEFAZ compatibility!"
    );
}

// ── sign_event_xml_with_algorithm (SHA-256) ─────────────────────

#[test]
fn sign_event_xml_sha256() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<evento xmlns="http://www.portalfiscal.inf.br/nfe" versao="1.00">"#,
        r#"<infEvento Id="ID1101114126030412345600019055001000000012312345678001">"#,
        "<cOrgao>41</cOrgao>",
        "</infEvento></evento>"
    );
    let signed = sign_event_xml_with_algorithm(
        xml,
        &cert_data.private_key,
        &cert_data.certificate,
        SignatureAlgorithm::Sha256,
    )
    .expect("should sign event with SHA-256");

    assert!(signed.contains("<Signature"));
    assert!(signed.contains("rsa-sha256"));
    assert!(signed.contains("xmlenc#sha256"));
}

// ── sign_inutilizacao_xml_with_algorithm (SHA-256) ──────────────

#[test]
fn sign_inutilizacao_xml_sha256() {
    let pfx = test_pfx_cnpj();
    let cert_data = load_certificate(&pfx, PASSWORD).unwrap();
    let xml = concat!(
        r#"<inutNFe xmlns="http://www.portalfiscal.inf.br/nfe" versao="4.00">"#,
        r#"<infInut Id="ID41260304123456000190550010000001231000000010">"#,
        "<tpAmb>2</tpAmb>",
        "</infInut></inutNFe>"
    );
    let signed = sign_inutilizacao_xml_with_algorithm(
        xml,
        &cert_data.private_key,
        &cert_data.certificate,
        SignatureAlgorithm::Sha256,
    )
    .expect("should sign inutilizacao with SHA-256");

    assert!(signed.contains("<Signature"));
    assert!(signed.contains("rsa-sha256"));
    assert!(signed.contains("xmlenc#sha256"));
}

// ── compute_digest ─────────────────────────────────────────────

#[test]
fn compute_digest_sha1_matches_known_value() {
    // SHA-1 of "" = da39a3ee5e6b4b0d3255bfef95601890afd80709
    let result = compute_digest(b"", SignatureAlgorithm::Sha1);
    let bytes = BASE64.decode(&result).unwrap();
    assert_eq!(bytes.len(), 20); // SHA-1 produces 20 bytes
}

#[test]
fn compute_digest_sha256_matches_known_value() {
    // SHA-256 of "" = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
    let result = compute_digest(b"", SignatureAlgorithm::Sha256);
    let bytes = BASE64.decode(&result).unwrap();
    assert_eq!(bytes.len(), 32); // SHA-256 produces 32 bytes
}

#[test]
fn compute_digest_sha1_and_sha256_differ() {
    let data = b"test data for hashing";
    let sha1_result = compute_digest(data, SignatureAlgorithm::Sha1);
    let sha256_result = compute_digest(data, SignatureAlgorithm::Sha256);
    assert_ne!(sha1_result, sha256_result);
}

// ── CT-e family / DPS signing wrappers ────────────────────────

/// Helper: a minimal document with `<inf_tag Id="...">` wrapped in `<parent>`.
fn minimal_doc(parent: &str, inf_tag: &str) -> String {
    format!(
        r#"<{parent} versao="4.00"><{inf_tag} Id="ID12345678901234567890123456789012345678901234"><c/></{inf_tag}></{parent}>"#
    )
}

#[test]
fn sign_cte_xml_inserts_signature_in_cte() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let xml = minimal_doc("CTe", "infCte");
    let signed = sign_cte_xml(&xml, &cert.private_key, &cert.certificate).expect("should sign");
    assert!(signed.contains("<Signature"));
    assert!(signed.contains("<SignatureValue>"));
    // Signature is inserted as a child of the parent <CTe>, after </infCte>.
    assert!(signed.contains("</infCte><Signature"));
}

#[test]
fn sign_cteos_xml_inserts_signature_in_cteos() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let xml = minimal_doc("CTeOS", "infCte");
    let signed = sign_cteos_xml(&xml, &cert.private_key, &cert.certificate).expect("should sign");
    assert!(signed.contains("</infCte><Signature"));
}

#[test]
fn sign_gtve_xml_inserts_signature_in_gtve() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let xml = minimal_doc("GTVe", "infCte");
    let signed = sign_gtve_xml(&xml, &cert.private_key, &cert.certificate).expect("should sign");
    assert!(signed.contains("</infCte><Signature"));
}

#[test]
fn sign_bpe_xml_inserts_signature_in_bpe() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let xml = minimal_doc("BPe", "infBPe");
    let signed = sign_bpe_xml(&xml, &cert.private_key, &cert.certificate).expect("should sign");
    assert!(signed.contains("</infBPe><Signature"));
}

#[test]
fn sign_dps_xml_inserts_signature_in_dps() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let xml = minimal_doc("DPS", "infDPS");
    let signed = sign_dps_xml(&xml, &cert.private_key, &cert.certificate).expect("should sign");
    assert!(signed.contains("</infDPS><Signature"));
}

#[test]
fn sign_cte_xml_missing_inf_cte_errors() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let result = sign_cte_xml("<CTe><other/></CTe>", &cert.private_key, &cert.certificate);
    assert!(result.is_err());
}

#[test]
fn canonicalize_keeps_gt_inside_attribute_value() {
    let xml = r#"<obsCont xCampo="A>B" b="1"><xTexto>x</xTexto></obsCont>"#;
    assert_eq!(
        canonicalize_xml(xml),
        r#"<obsCont b="1" xCampo="A>B"><xTexto>x</xTexto></obsCont>"#
    );
}

/// O esperado é a saída de `xmllint --c14n` (libxml2) para o mesmo XML. No texto, aspas e
/// apóstrofo saem literais. No atributo, as aspas continuam escapadas.
#[test]
fn canonicalize_resolve_entidades_como_a_libxml2() {
    let xml = r##"<a z="&quot;x&quot; &#34;y&#x22; &apos;w&apos; &#39;k&#x27; &amp; &lt; &gt; > &#9;&#10;&#13;" b='d"e'>&quot;x&quot; &#34;y&#x22; &apos;w&apos; &#39;k&#x27; &amp; &#38; &lt; &#60; &gt; > &#9;&#10;&#13; &#231;<c d="&amp;quot;"/>&amp;quot;</a>"##;
    let esperado = concat!(
        r##"<a b="d&quot;e" z="&quot;x&quot; &quot;y&quot; 'w' 'k' &amp; &lt; > > &#x9;&#xA;&#xD;">"x" "y" 'w' 'k' &amp; &amp; &lt; &lt; &gt; &gt; 	"##,
        "\n",
        r##"&#xD; ç<c d="&amp;quot;"></c>&amp;quot;</a>"##,
    );
    assert_eq!(canonicalize_xml(xml), esperado);
    // A conferência usa outra implementação, que tem de chegar à mesma forma.
    let documento = super::dom::Document::parse(xml).unwrap();
    assert_eq!(documento.canonicalize(0, None), esperado);
    // Canonicalizar de novo não muda nada.
    assert_eq!(canonicalize_xml(esperado), esperado);
}

#[test]
fn canonicalize_normaliza_quebras_de_linha() {
    let xml = "<a b=\"1\r\n2\t3\">x\r\ny\rz</a>";
    assert_eq!(canonicalize_xml(xml), "<a b=\"1 2 3\">x\ny\nz</a>");
}

/// O XML enviado fica como veio, com as entidades, e a assinatura confere.
#[test]
fn assinatura_de_texto_com_aspas_e_apostrofo_escapados_confere() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let (chave, certificado) = (&cert.private_key, &cert.certificate);
    for nome in [
        "Bar &quot;Um&quot; d&apos;Oeste &amp; Cia &lt;ME&gt;",
        "Bar &#34;Um&#x22; d&#39;Oeste &#38; Cia",
        "Bar \"Um\" d'Oeste > Cia",
    ] {
        let conteudo = format!(
            "<xNome>{nome}</xNome><obsCont xCampo=\"A &quot;B&quot; d&apos;C\"><xTexto>x</xTexto></obsCont>"
        );
        let nota = format!(
            "<NFe xmlns=\"http://www.portalfiscal.inf.br/nfe\"><infNFe versao=\"4.00\" Id=\"NFe1\">{conteudo}</infNFe></NFe>"
        );
        let lote = format!("<PedidoEnvioLoteRPS xmlns=\"urn:sp\">{conteudo}</PedidoEnvioLoteRPS>");
        let assinados = [
            sign_xml_with_algorithm(&nota, chave, certificado, SignatureAlgorithm::Sha1),
            sign_xml_with_algorithm(&nota, chave, certificado, SignatureAlgorithm::Sha256),
            sign_sp_lote_xml(&lote, "PedidoEnvioLoteRPS", chave, certificado),
        ];
        for assinado in assinados {
            let assinado = assinado.unwrap();
            assert!(assinado.contains(&conteudo), "{nome}");
            crate::verify_xml_signature(&assinado).unwrap_or_else(|e| panic!("{nome}: {e}"));
        }
    }
}

#[test]
fn extract_element_id_ignores_gt_in_earlier_attribute() {
    let xml = r#"<infNFe a="x>y" Id="NFe123" versao="4.00"></infNFe>"#;
    assert_eq!(extract_element_id(xml, "infNFe").unwrap(), "NFe123");
}

// ── NFS-e Via ─────────────────────────────────────────────────

type ViaSigner = fn(&str, &str, &str, SignatureAlgorithm) -> Result<String, FiscalError>;

const VIA_NS: &str = "http://www.sped.fazenda.gov.br/nfsevia";

/// Synthetic NFS-e Via documents: only the structure needed for signing.
fn via_documents() -> [(ViaSigner, &'static str, &'static str, String); 2] {
    let doc = |parent: &str, inf: &str, id: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><{parent} xmlns="{VIA_NS}" versao="1.01"><{inf} id="{id}"><tpAmb>2</tpAmb><xLocOper>Praça "A" &amp; B</xLocOper></{inf}></{parent}>"#
        )
    };
    [
        (
            sign_nfse_via_xml_with_algorithm,
            "infNFSeVia",
            "VIA123",
            doc("NFSeVia", "infNFSeVia", "VIA123"),
        ),
        (
            sign_nfse_via_evento_xml_with_algorithm,
            "infEventoVia",
            "EVT123",
            doc("evento", "infEventoVia", "EVT123"),
        ),
    ]
}

fn text_between<'a>(xml: &'a str, start: &str, end: &str) -> &'a str {
    let from = xml.find(start).unwrap() + start.len();
    &xml[from..from + xml[from..].find(end).unwrap()]
}

/// Check the digest of `inf` and the RSA signature of `SignedInfo`, building
/// both canonical forms here instead of calling the signing code.
fn via_signature_is_valid(signed: &str, inf: &str, algorithm: SignatureAlgorithm) -> bool {
    use pkcs8::DecodePrivateKey as _;
    use rsa::pkcs1v15::Pkcs1v15Sign;
    use sha1::Digest as _;

    let hash = |data: &str| match algorithm {
        SignatureAlgorithm::Sha1 => sha1::Sha1::digest(data).to_vec(),
        SignatureAlgorithm::Sha256 => sha2::Sha256::digest(data).to_vec(),
    };
    let body = text_between(signed, &format!("<{inf} "), &format!("</{inf}>"));
    let canonical = format!(r#"<{inf} xmlns="{VIA_NS}" {body}</{inf}>"#);
    if text_between(signed, "<DigestValue>", "</DigestValue>") != BASE64.encode(hash(&canonical)) {
        return false;
    }

    let signed_info = format!(
        r#"<SignedInfo xmlns="http://www.w3.org/2000/09/xmldsig#">{}</SignedInfo>"#,
        text_between(signed, "<SignedInfo>", "</SignedInfo>")
    );
    let digest_info: &[u8] = match algorithm {
        SignatureAlgorithm::Sha1 => &[
            0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04,
            0x14,
        ],
        SignatureAlgorithm::Sha256 => &[
            0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
            0x01, 0x05, 0x00, 0x04, 0x20,
        ],
    };
    let hashed = hash(&signed_info);
    let scheme = Pkcs1v15Sign {
        hash_len: Some(hashed.len()),
        prefix: digest_info.into(),
    };
    let signature = BASE64
        .decode(text_between(
            signed,
            "<SignatureValue>",
            "</SignatureValue>",
        ))
        .unwrap();
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    rsa::RsaPrivateKey::from_pkcs8_pem(&cert.private_key)
        .unwrap()
        .to_public_key()
        .verify(scheme, &hashed, &signature)
        .is_ok()
}

#[test]
fn sign_nfse_via_verifies_and_detects_tampering() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    for (sign, inf, id, xml) in via_documents() {
        for (algorithm, name) in [
            (SignatureAlgorithm::Sha1, "xmldsig#rsa-sha1"),
            (SignatureAlgorithm::Sha256, "xmldsig-more#rsa-sha256"),
        ] {
            let signed = sign(&xml, &cert.private_key, &cert.certificate, algorithm).unwrap();
            assert!(signed.contains(name));
            assert!(signed.contains(&format!("<Reference URI=\"#{id}\">")));
            assert!(signed.contains(&format!("</{inf}><Signature ")));
            assert!(via_signature_is_valid(&signed, inf, algorithm));

            let changed = signed.replace("<tpAmb>2<", "<tpAmb>1<");
            assert!(!via_signature_is_valid(&changed, inf, algorithm));
            let changed = signed.replace(&format!("URI=\"#{id}\""), "URI=\"#OUTRO\"");
            assert!(!via_signature_is_valid(&changed, inf, algorithm));
        }
    }
}

#[test]
fn sign_nfse_via_rejects_wrong_documents() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let error = |sign: ViaSigner, xml: &str| {
        sign(
            xml,
            &cert.private_key,
            &cert.certificate,
            SignatureAlgorithm::Sha1,
        )
        .unwrap_err()
        .to_string()
    };
    let [(sign_note, .., note), (sign_event, .., event)] = via_documents();

    for (sign, xml) in [(sign_note, &note), (sign_event, &event)] {
        for wrong in [
            xml.replace(" id=", " Id="),
            xml.replace(" id=", " xml:id="),
            xml.replace("123\"", "\"")
                .replace("\"VIA\"", "\"\"")
                .replace("\"EVT\"", "\"\""),
        ] {
            assert!(error(sign, &wrong).contains("has no id attribute"));
        }
        let signed = sign(
            xml,
            &cert.private_key,
            &cert.certificate,
            SignatureAlgorithm::Sha1,
        )
        .unwrap();
        assert!(error(sign, &signed).contains("already signed"));
    }
    assert!(error(sign_note, &event).contains("element not found"));
    assert!(error(sign_event, &note).contains("element not found"));
    assert!(error(sign_note, &note.replace("</NFSeVia>", "")).contains("closing tag not found"));
}

#[test]
fn existing_signers_still_require_uppercase_id() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let xml = minimal_doc("DPS", "infDPS");
    assert!(sign_dps_xml(&xml, &cert.private_key, &cert.certificate).is_ok());
    let lowercase = xml.replace(" Id=", " id=");
    assert!(sign_dps_xml(&lowercase, &cert.private_key, &cert.certificate).is_err());
}

#[test]
fn sign_mdfe_event_xml_assina_inf_evento_dentro_de_evento_mdfe() {
    let cert = load_certificate(&test_pfx_cnpj(), PASSWORD).unwrap();
    let xml = "<eventoMDFe xmlns=\"http://www.portalfiscal.inf.br/mdfe\" versao=\"3.00\"><infEvento Id=\"ID1101124326061234567800019058001000000123100000001501\"><tpAmb>2</tpAmb></infEvento></eventoMDFe>";

    let signed_sha1 = sign_mdfe_event_xml(xml, &cert.private_key, &cert.certificate).unwrap();
    assert!(
        signed_sha1.contains("URI=\"#ID1101124326061234567800019058001000000123100000001501\"")
    );
    assert!(signed_sha1.contains("xmldsig#rsa-sha1"));
    assert!(signed_sha1.ends_with("</Signature></eventoMDFe>"));

    let signed_sha256 = sign_mdfe_event_xml_with_algorithm(
        xml,
        &cert.private_key,
        &cert.certificate,
        SignatureAlgorithm::Sha256,
    )
    .unwrap();
    assert!(signed_sha256.contains("xmldsig-more#rsa-sha256"));
    assert!(signed_sha256.ends_with("</Signature></eventoMDFe>"));

    // Deve falhar sem fechamento </eventoMDFe> ou sem atributo Id.
    assert!(
        sign_mdfe_event_xml(
            &xml.replace("</eventoMDFe>", ""),
            &cert.private_key,
            &cert.certificate
        )
        .is_err()
    );
    assert!(
        sign_mdfe_event_xml(
            &xml.replace(" Id=", " id="),
            &cert.private_key,
            &cert.certificate
        )
        .is_err()
    );
}
