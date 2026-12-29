//! The app's reach to the web: a maker's page read as text and a file downloaded, over HTTPS checked
//! against the system's trust store. Checks inject their own and never reach the network.

use oni_i18n::tr;
use oni_library::refusal;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::Duration;

/// Long enough for a 44 MB archive on a slow line, short enough that a dead host gives up.
const TIMEOUT: Duration = Duration::from_secs(300);

/// A gigabyte's download gives up only when its bytes stop coming this long.
const STALL: Duration = Duration::from_secs(60);

fn builder() -> reqwest::ClientBuilder {
    static PROVIDER: Once = Once::new();
    PROVIDER.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    reqwest::Client::builder().user_agent(crate::version::user_agent())
}

fn client() -> Result<reqwest::Client, String> {
    builder().timeout(TIMEOUT).build().map_err(said)
}

fn run<T>(work: impl std::future::Future<Output = Result<T, String>>) -> Result<T, String> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| refusal::cause(&e))?.block_on(work)
}

/// Why the web answered nothing useful, in words a reader knows: the library's own, its address left out, go to the log.
fn said(error: reqwest::Error) -> String {
    let error = error.without_url();
    refusal::logged(&error);
    if let Some(code) = error.status() {
        return oni_i18n::tr!("the site answered with error {code}", code = code.as_u16());
    }
    if error.is_timeout() {
        tr("the site did not answer in time")
    } else if error.is_connect() {
        tr("the site cannot be reached, check the connection")
    } else {
        tr("the connection failed")
    }
    .into()
}

/// The page's body as text, on the calling thread.
pub fn text(url: &str) -> Result<String, String> {
    run(async {
        let response = client()?.get(url).send().await.and_then(reqwest::Response::error_for_status).map_err(said)?;
        response.text().await.map_err(said)
    })
}

/// A JSON body posted with a 30 s limit, as `BugReport.send` posts it; the status code answered.
pub fn post_json(url: &str, body: String) -> Result<u16, String> {
    run(async {
        let response = client()?
            .post(url)
            .timeout(Duration::from_secs(30))
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(said)?;
        Ok(response.status().as_u16())
    })
}

/// Where a download from `url` lands: the link's last name made one portable file inside `folder`,
/// as a decoded `%5C` or `C:` would lead a Windows path out of it.
fn landing(url: &str, folder: &Path) -> PathBuf {
    let name = url::Url::parse(url)
        .ok()
        .map(|u| oni_colour::paper_source::decoded_path(&u))
        .and_then(|p| p.rsplit('/').next().map(oni_library::file_names::portable))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "download".into());
    oni_library::file_names::inside(folder, &name).unwrap_or_else(|| folder.join("download"))
}

/// The file written into `folder` under the link's own name.
pub fn download(url: &str, folder: &Path) -> Result<PathBuf, String> {
    let path = landing(url, folder);
    let bytes = run(async {
        let response = client()?.get(url).send().await.and_then(reqwest::Response::error_for_status).map_err(said)?;
        response.bytes().await.map_err(said)
    })?;
    std::fs::create_dir_all(folder).map_err(|e| refusal::cause(&e))?;
    std::fs::write(&path, &bytes).map_err(|e| refusal::cause(&e))?;
    Ok(path)
}

/// `download` streamed for a file too large to hold: `going` hears the bytes written and the length
/// announced, and stops it by answering false; the file shows under its name only once whole.
pub fn download_counted(url: &str, folder: &Path, going: &dyn Fn(u64, Option<u64>) -> bool) -> Result<PathBuf, String> {
    use std::io::Write;
    let path = landing(url, folder);
    std::fs::create_dir_all(folder).map_err(|e| refusal::cause(&e))?;
    oni_settings::atomic::write_with(&path, |file| {
        run(async {
            let client = builder().read_timeout(STALL).build().map_err(said)?;
            let mut response = client.get(url).send().await.and_then(reqwest::Response::error_for_status).map_err(said)?;
            let total = response.content_length();
            let mut file = std::io::BufWriter::new(file);
            let mut written = 0u64;
            while let Some(chunk) = response.chunk().await.map_err(said)? {
                file.write_all(&chunk).map_err(|e| refusal::cause(&e))?;
                written += chunk.len() as u64;
                if !going(written, total) {
                    return Err(String::new());
                }
            }
            file.flush().map_err(|e| refusal::cause(&e))?;
            match total {
                Some(total) if total != written => Err(tr("the download ended before the file did").into()),
                _ => Ok(()),
            }
        })
        .map_err(|why| refusal::own(std::io::ErrorKind::Other, why))
    })
    .map_err(|e| refusal::cause(&e))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_lands_inside_its_folder_whatever_the_link_spells() {
        let folder = Path::new("/scratch/paper-download-1");
        for url in [
            "https://cdn.shopify.com/x/..%5C..%5C..%5CUsers%5CPublic%5Cfoo.icc.zip",
            "https://cdn.shopify.com/x/C:%5CUsers%5Cfoo.icc",
            "https://cdn.shopify.com/x/..",
        ] {
            let path = landing(url, folder);
            assert_eq!(path.parent(), Some(folder), "{url} → {}", path.display());
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(!name.contains(['\\', ':', '/']) && name != "..", "{url} → {name}");
        }
        // Twin: a plain link keeps its own name.
        assert_eq!(landing("https://www.example.com/profiles/Hahnemuhle%20PhotoRag.icc", folder), folder.join("Hahnemuhle PhotoRag.icc"));
    }

    #[test]
    fn a_site_out_of_reach_is_told_in_words_and_a_download_stopped_says_nothing() {
        // A port of this machine nothing listens on.
        let url = "http://127.0.0.1:1/";
        assert_eq!(text(url), Err("the site cannot be reached, check the connection".into()));
        let folder = oni_fixtures::scratch("web-unreached");
        assert_eq!(download_counted(url, &folder, &|_, _| true), Err("the site cannot be reached, check the connection".into()));
        // Twin: the library's own words name its request, not the cause.
        let raw = run(async { client()?.get(url).send().await.map(|_| String::new()).map_err(|e| e.to_string()) });
        assert!(raw.unwrap_err().contains("error sending request"));
        assert_eq!(refusal::cause(&refusal::own(std::io::ErrorKind::Other, "")), "", "a download the hand stopped");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
