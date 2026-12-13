//! Read-only source replay audit. Reports differences without modifying reviews.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(crate) fn body<'a>(row: &'a Value, pointer: &str, hash_key: &str) -> Result<&'a str, String> {
    let body = row
        .pointer(pointer)
        .and_then(Value::as_str)
        .ok_or("missingCapturedBody")?;
    let digest = format!("{:x}", Sha256::digest(body.as_bytes()));
    if row[hash_key] != digest {
        return Err("sourceHashMismatch".into());
    }
    Ok(body)
}

pub(crate) fn run(
    country: &str,
    decode: impl Fn(&Value) -> Result<Option<crate::CompanyLookupResult>, String>,
) {
    let manifest =
        std::env::var("REGISTRY_AUDIT_INPUT").expect("explicit local audit manifest required");
    let runs: Value = serde_json::from_slice(&std::fs::read(manifest).unwrap()).unwrap();
    let output =
        std::env::var("REGISTRY_AUDIT_OUTPUT").expect("separate derived output folder required");
    let mut cases = Vec::new();
    for run in runs
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["country"] == country)
    {
        let path = Path::new(run["path"].as_str().unwrap());
        let source = std::fs::read_to_string(path).unwrap();
        assert!(source.ends_with('\n'), "partial journal must be preserved");
        let review_path = path.with_file_name("expectations.json");
        let reviews: Value = if review_path.exists() {
            serde_json::from_slice(&std::fs::read(review_path).unwrap()).unwrap()
        } else {
            Value::Null
        };
        for line in source.lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            let id = row["id"]
                .as_str()
                .or_else(|| row["taxId"].as_str())
                .expect("identity required");
            let mut result =
                json!({"id":id,"country":country,"sourcePath":path,"sourceHash":row["bodySha256"]});
            match decode(&row) {
                Ok(Some(common)) => {
                    let quality = crate::model::company_validation::ensure_resolved(common.clone());
                    let actual = serde_json::to_value(common).unwrap();
                    let review = &reviews[id];
                    let bound = !review.is_null()
                        && review["bodySha256"] == row["bodySha256"]
                        && (row["captureSha256"].is_null()
                            || review["captureSha256"] == row["captureSha256"]);
                    let mut diffs = Vec::new();
                    if let Some(fields) = review["fields"].as_object() {
                        for (pointer, expected) in fields {
                            if actual.pointer(pointer) != Some(expected) {
                                diffs.push(json!({"pointer":pointer,"expected":expected,"actual":actual.pointer(pointer)}));
                            }
                        }
                    }
                    result["reviewBound"] = json!(bound);
                    result["differences"] = json!(diffs);
                    result["validationStatus"] = json!(if quality.is_err() {
                        "unresolved"
                    } else if bound
                        && diffs.is_empty()
                        && review["fields"]["/status"] == actual["status"]
                    {
                        "verifiedPositive"
                    } else {
                        "needsReview"
                    });
                    result["lookupError"] = quality
                        .err()
                        .map(|e| serde_json::to_value(e).unwrap())
                        .unwrap_or(Value::Null);
                    result["actual"] = actual;
                }
                Ok(None) => result["validationStatus"] = json!("negativeObservation"),
                Err(error) => {
                    result["validationStatus"] = json!("failed");
                    result["error"] = json!(error);
                }
            }
            cases.push(result);
        }
    }
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(
        Path::new(&output).join(format!("{country}.json")),
        serde_json::to_vec_pretty(&cases).unwrap(),
    )
    .unwrap();
    println!("{country}: audited {} retained observations", cases.len());
}

macro_rules! define_simple_probe {
    (
        country = $country:literal,
        env = $env:literal,
        id = $id:ident,
        client = $client:ident,
        facade = $facade:ident
    ) => {
        use super::*;
        use serde_json::{Value, json};
        use sha2::{Digest, Sha256};
        use std::{collections::HashSet, io::Write, path::PathBuf, time::Duration};

        fn hash(bytes: &[u8]) -> String {
            format!("{:x}", Sha256::digest(bytes))
        }

        #[tokio::test]
        #[ignore = concat!("explicit bounded authorized collection only; ", $env, " manifest required")]
        async fn live_registry_batch() {
            let folder = PathBuf::from(std::env::var($env).unwrap());
            let manifest: Value =
                serde_json::from_slice(&std::fs::read(folder.join("manifest.json")).unwrap())
                    .unwrap();
            let ids: Vec<String> = serde_json::from_value(manifest["ids"].clone()).unwrap();
            assert!(!ids.is_empty() && ids.len() <= 100);
            assert_eq!(ids.len(), ids.iter().collect::<HashSet<_>>().len());
            for id in &ids {
                $id::parse(id).unwrap();
            }
            // Never silently resume attempted identifiers or bypass a preceding cooldown.
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join("observations.jsonl"))
                .unwrap();
            let native = $client::new().unwrap();
            let client = crate::Client::$facade(native.clone());
            for id in ids {
                native.begin_capture();
                let result = client.lookup_company(&id, $country).await;
                let capture = native.take_capture();
                let raw = capture["body"].as_str();
                let mut row = json!({
                    "id": id,
                    "checkedAt": jiff::Timestamp::now().to_string(),
                    "capture": capture,
                    "bodySha256": raw.map(|b| hash(b.as_bytes()))
                });
                let failed = result.is_err();
                match result {
                    Ok(value) => row["result"] = serde_json::to_value(value).unwrap(),
                    Err(e) => {
                        row["error"] = json!(format!("{e:?}"));
                        row["lookupError"] = serde_json::to_value(e).unwrap();
                    }
                }
                writeln!(output, "{}", serde_json::to_string(&row).unwrap()).unwrap();
                output.sync_all().unwrap();
                println!("{id}: success={}", !failed);
                if failed {
                    panic!(
                        "Stopped after provider/parser error; preserve original journal before recovery"
                    );
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        }

        #[test]
        #[ignore = concat!("offline replay only; requires retained ", $env, " source observations")]
        fn replay_registry_batch() {
            let folder = PathBuf::from(std::env::var($env).unwrap());
            let manifest: Value =
                serde_json::from_slice(&std::fs::read(folder.join("manifest.json")).unwrap())
                    .unwrap();
            let selected: Vec<String> = serde_json::from_value(manifest["ids"].clone()).unwrap();
            let source = std::fs::read_to_string(folder.join("observations.jsonl")).unwrap();
            assert!(source.ends_with('\n'), "preserve incomplete journal");
            let expectations: Value =
                serde_json::from_slice(&std::fs::read(folder.join("expectations.json")).unwrap())
                    .unwrap();
            let mut replay = Vec::new();
            for line in source.lines() {
                let row: Value = serde_json::from_str(line).unwrap();
                let id = $id::parse(row["id"].as_str().unwrap()).unwrap();
                let raw = row["capture"]["body"].as_str().unwrap();
                assert_eq!(row["bodySha256"], hash(raw.as_bytes()));
                let native = decode::decode(raw.as_bytes(), &id).unwrap();
                let common: crate::CompanyLookupResult = native.into();
                let actual = serde_json::to_value(common).unwrap();
                let review = &expectations[id.as_str()];
                assert_eq!(review["bodySha256"], row["bodySha256"]);
                for (pointer, expected) in review["fields"].as_object().expect("review required") {
                    assert_eq!(
                        actual.pointer(pointer),
                        Some(expected),
                        "{} {pointer}",
                        id.as_str()
                    );
                }
                let validation_status =
                    crate::test_support::company_validation::classify(&actual, &review["fields"]);
                replay.push(json!({
                    "id": id.as_str(),
                    "actual": actual,
                    "validationStatus": validation_status,
                    "unresolvedDetail": if validation_status == "unresolved" {
                        crate::test_support::company_validation::unresolved_detail(&actual)
                    } else {
                        Value::Null
                    }
                }));
            }
            std::fs::write(
                folder.join("validation-summary.json"),
                serde_json::to_vec_pretty(&crate::test_support::company_validation::summary(
                    &replay, &selected,
                ))
                .unwrap(),
            )
            .unwrap();
            std::fs::write(
                folder.join("offline-replay.json"),
                serde_json::to_vec_pretty(&replay).unwrap(),
            )
            .unwrap();
        }

        #[test]
        #[ignore = "offline audit of explicitly selected retained responses; never collects"]
        fn audit_retained_registry_responses() {
            crate::test_support::retained_registry::run($country, |row| {
                let id = $id::parse(row["id"].as_str().ok_or("missingIdentity")?)
                    .map_err(|e| e.to_string())?;
                let raw =
                    crate::test_support::retained_registry::body(row, "/capture/body", "bodySha256")?;
                if row["capture"]["httpStatus"] != 200 {
                    return Err("nonSuccessHttpStatus".into());
                }
                decode::decode(raw.as_bytes(), &id)
                    .map(|v| Some(v.into()))
                    .map_err(|e| e.to_string())
            });
        }
    };
}
pub(crate) use define_simple_probe;
