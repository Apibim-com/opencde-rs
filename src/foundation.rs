//! [Foundation API 1.1](https://github.com/buildingSMART/foundation-API/tree/release_1_1), the common
//! part of all openCDE APIs.

use std::fmt;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::validate::{Check, Validate, ValidationError};

/// Path of the versions service. It is the same on every server.
pub const VERSIONS_PATH: &str = "/foundation/versions";

/// Answer of `GET /foundation/versions`: the APIs a server supports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    /// One entry for each version of each API.
    pub versions: Vec<ApiVersion>,
}

impl Versions {
    /// Finds an API, for example `find("bcf", "3.0")`.
    #[must_use]
    pub fn find(&self, api_id: &str, version_id: &str) -> Option<&ApiVersion> {
        self.versions
            .iter()
            .find(|version| version.api_id == api_id && version.version_id == version_id)
    }
}

/// One supported version of an API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiVersion {
    /// `foundation`, `documents` or `bcf`.
    pub api_id: String,
    /// For example `1.1`.
    pub version_id: String,
    /// Address of the specification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detailed_version: Option<String>,
    /// Where the API is. Without it, the API is at the default path on the same server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_base_url: Option<String>,
}

open_enum! {
    /// A way to get an OAuth 2.0 access token.
    OAuth2Flow {
        /// The user signs in on the server's own page. The only flow that is still recommended.
        AuthorizationCode = "authorization_code_grant",
        /// The token is part of the redirect address.
        Implicit = "implicit_grant",
        /// The application asks for the user's password.
        Password = "resource_owner_password_credentials_grant",
    }
}

/// Answer of `GET /foundation/{version}/auth`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthenticationInfo {
    /// Page where the user signs in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth2_auth_url: Option<String>,
    /// Address for token requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth2_token_url: Option<String>,
    /// Address where an application can register itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth2_dynamic_client_reg_url: Option<String>,
    /// Whether HTTP Basic is supported. If this is missing, it is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_basic_supported: Option<bool>,
    /// Supported ways to get a token.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub supported_oauth2_flows: Option<Vec<OAuth2Flow>>,
}

impl Validate for AuthenticationInfo {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check.that(
            self.oauth2_auth_url.is_some() == self.oauth2_token_url.is_some(),
            "oauth2_token_url",
            "must be present together with oauth2_auth_url",
        );
        check.finish()
    }
}

/// Request of an application that registers itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientRegistration {
    /// Name to show to the user.
    pub client_name: String,
    /// What the application does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_description: Option<String>,
    /// Page with more information.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_url: Option<String>,
    /// Where the user returns after giving access.
    pub redirect_url: String,
}

impl Validate for ClientRegistration {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check.not_empty(&self.client_name, "client_name");
        check.that(
            Url::parse(&self.redirect_url).is_ok_and(|url| is_browser_target(&url)),
            "redirect_url",
            "must be an http or https address without a user name",
        );
        check.finish()
    }
}

/// Answer to [`ClientRegistration`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredClient {
    /// Public identifier of the application.
    pub client_id: String,
    /// Secret of the application. `Debug` does not show it.
    pub client_secret: String,
}

impl fmt::Debug for RegisteredClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegisteredClient")
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

/// Answer of `GET /foundation/{version}/current-user`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    /// Identifier, usually an email address.
    pub id: String,
    /// Name to show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Body of every error response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// Description of the problem.
    pub message: String,
}

/// Whether a browser may be sent to this address: `http` or `https`, with a host and without
/// credentials. This refuses `javascript:`, `file:` and similar addresses.
pub(crate) fn is_browser_target(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
}
