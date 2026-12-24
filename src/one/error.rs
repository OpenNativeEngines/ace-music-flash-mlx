use serde::Serialize;

pub(super) type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Code {
    DraftRequired,
    InvalidRequest,
    UnsupportedOperation,
    UnsupportedOption,
    DeviceUnavailable,
    ModelMissing,
    ModelInvalid,
    OutputFailed,
    InferenceFailed,
}

impl Code {
    pub fn exit(self) -> i32 {
        match self {
            Self::DraftRequired
            | Self::InvalidRequest
            | Self::UnsupportedOperation
            | Self::UnsupportedOption => 2,
            Self::DeviceUnavailable => 3,
            Self::ModelMissing | Self::ModelInvalid => 4,
            Self::OutputFailed => 5,
            Self::InferenceFailed => 6,
        }
    }

    /// `field` names the input key or flag, which may be empty. None marks a general failure.
    pub fn error<'a>(
        self,
        field: impl Into<Option<&'a str>>,
        message: impl Into<String>,
        hint: &'static str,
    ) -> Failure {
        Failure {
            code: self,
            field: field.into().map(str::to_owned),
            message: message.into(),
            hint,
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct Failure {
    pub code: Code,
    field: Option<String>,
    message: String,
    hint: &'static str,
}
