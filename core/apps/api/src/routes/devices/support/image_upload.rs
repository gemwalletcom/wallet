use primitives::ImageType;

use crate::error::ApiError;

#[derive(Debug, Clone)]
pub struct SupportImageUploadConfig {
    allowed_types: Vec<ImageType>,
    min_bytes: usize,
    pub max_bytes: usize,
}

impl SupportImageUploadConfig {
    pub fn new(types: &[String], min_bytes: usize, max_bytes: usize) -> Result<Self, String> {
        let allowed_types: Vec<ImageType> = types
            .iter()
            .map(|value| ImageType::from_label(value).ok_or_else(|| format!("unsupported support image type: {value}")))
            .collect::<Result<_, _>>()?;

        if allowed_types.is_empty() {
            return Err("support image types cannot be empty".to_string());
        }

        Ok(Self { allowed_types, min_bytes, max_bytes })
    }

    fn allows(&self, image_type: ImageType) -> bool {
        self.allowed_types.contains(&image_type)
    }
}

#[derive(Debug)]
pub struct ValidatedSupportImage {
    pub data: Vec<u8>,
    pub file_name: String,
    pub content_type: String,
}

pub fn validate_support_image_upload(config: &SupportImageUploadConfig, file_name: Option<String>, content_type: &str, data: Vec<u8>) -> Result<ValidatedSupportImage, ApiError> {
    let media_type = content_type.split(';').next().unwrap_or_default().trim();
    let content_image_type = if let Some(subtype) = media_type.strip_prefix("image/") {
        ImageType::from_label(subtype).filter(|image_type| {
            let mime_type = image_type.mime_type();

            config.allowed_types.iter().any(|allowed_type| allowed_type.mime_type() == mime_type)
        })
    } else {
        None
    }
    .ok_or_else(|| ApiError::bad_request("Image upload type is not supported"))?;

    if data.len() < config.min_bytes {
        return Err(ApiError::bad_request("Image upload is too small"));
    }

    let bytes_image_type = ImageType::from_magic_bytes(&data).ok_or_else(|| ApiError::bad_request("Image upload is not a valid image"))?;
    if bytes_image_type.mime_type() != content_image_type.mime_type() {
        return Err(ApiError::bad_request("Image content does not match Content-Type"));
    }

    let file_name = match file_name {
        Some(file_name) => {
            let extension_image_type = ImageType::from_extension(&file_name).ok_or_else(|| ApiError::bad_request("Image filename extension is not supported"))?;
            if !config.allows(extension_image_type) {
                return Err(ApiError::bad_request("Image filename extension is not supported"));
            }
            if extension_image_type.mime_type() != content_image_type.mime_type() {
                return Err(ApiError::bad_request("Image filename extension does not match Content-Type"));
            }
            file_name
        }
        None => format!("support.{}", content_image_type.extension()),
    };

    Ok(ValidatedSupportImage {
        data,
        file_name,
        content_type: content_image_type.mime_type().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{ImageType, MIME_TYPE_PNG};

    fn jpeg_bytes() -> Vec<u8> {
        let mut data = vec![0xFF, 0xD8, 0xFF];
        data.resize(SupportImageUploadConfig::mock().min_bytes, 0);
        data
    }

    fn png_bytes() -> Vec<u8> {
        let mut data = b"\x89PNG\r\n\x1A\n".to_vec();
        data.resize(SupportImageUploadConfig::mock().min_bytes, 0);
        data
    }

    #[test]
    fn validates_supported_image_upload() {
        let image = validate_support_image_upload(&SupportImageUploadConfig::mock(), Some("proof.png".to_string()), "image/png", png_bytes()).unwrap();

        assert_eq!(image.file_name, "proof.png");
        assert_eq!(image.content_type, MIME_TYPE_PNG);
    }

    #[test]
    fn validates_jpg_upload() {
        let image = validate_support_image_upload(&SupportImageUploadConfig::mock(), Some("proof.jpg".to_string()), "image/jpeg", jpeg_bytes()).unwrap();

        assert_eq!(image.file_name, "proof.jpg");
        assert_eq!(image.content_type, ImageType::Jpg.mime_type());
    }

    #[test]
    fn rejects_html_filename() {
        let error = validate_support_image_upload(&SupportImageUploadConfig::mock(), Some("proof.html".to_string()), "image/png", png_bytes()).unwrap_err();

        assert_eq!(error, ApiError::bad_request("Image filename extension is not supported"));
    }

    #[test]
    fn rejects_tiny_image_upload() {
        let error = validate_support_image_upload(&SupportImageUploadConfig::mock(), Some("proof.png".to_string()), "image/png", b"\x89PNG\r\n\x1A\n".to_vec()).unwrap_err();

        assert_eq!(error, ApiError::bad_request("Image upload is too small"));
    }

    #[test]
    fn rejects_mismatched_content_type() {
        let error = validate_support_image_upload(&SupportImageUploadConfig::mock(), Some("proof.jpg".to_string()), "image/jpeg", png_bytes()).unwrap_err();

        assert_eq!(error, ApiError::bad_request("Image content does not match Content-Type"));
    }

    #[test]
    fn rejects_non_image_bytes() {
        let mut data = b"<html></html>".to_vec();
        data.resize(SupportImageUploadConfig::mock().min_bytes, b' ');

        let error = validate_support_image_upload(&SupportImageUploadConfig::mock(), Some("proof.png".to_string()), "image/png", data).unwrap_err();

        assert_eq!(error, ApiError::bad_request("Image upload is not a valid image"));
    }

    #[test]
    fn rejects_type_not_allowed_by_config() {
        let config = SupportImageUploadConfig::new(&["jpeg".to_string()], 512, 1024).unwrap();
        let error = validate_support_image_upload(&config, Some("proof.png".to_string()), "image/png", png_bytes()).unwrap_err();

        assert_eq!(error, ApiError::bad_request("Image upload type is not supported"));
    }

    #[test]
    fn rejects_invalid_configured_type() {
        let error = SupportImageUploadConfig::new(&["html".to_string()], 512, 1024).unwrap_err();

        assert_eq!(error, "unsupported support image type: html");
    }
}
