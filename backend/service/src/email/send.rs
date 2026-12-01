use lettre::{
    address::AddressError,
    message::{header::ContentType, Attachment, Mailbox, MultiPart},
    Message, SmtpTransport, Transport,
};

/// A file sent with an email, e.g. a scheduled report's Excel file
#[derive(Debug, Clone)]
pub struct EmailAttachment {
    pub file_name: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

// This enum defines the errors that can occur when sending an email.
// It provides a is_permanent method to check if the error is permanent or temporary.
#[derive(Debug)]
pub enum EmailSendError {
    AddressError(String),
    MessageBuildError(lettre::error::Error),
    AttachmentError(String),
    SmtpError(lettre::transport::smtp::Error),
}

impl EmailSendError {
    pub fn is_permanent(&self) -> bool {
        match self {
            EmailSendError::AddressError(_) => true,
            EmailSendError::MessageBuildError(_) => true,
            EmailSendError::AttachmentError(_) => true,
            EmailSendError::SmtpError(e) => e.is_permanent(),
        }
    }
}

/**
    send_email takes a mailer (provided as a SmtpTransport), a from address (provided as a Mailbox),
    with a subject (provided as a string) and a body (provided as a string).
    It returns an error format with either a permanent error (which should be logged and not retried)
    or a temporary error (which should be logged and retried).
*/
pub fn send_email(
    mailer: &SmtpTransport,
    from: Mailbox,
    to: String,
    subject: String,
    html_body: String,
    text_body: String,
    attachment: Option<EmailAttachment>,
) -> Result<(), EmailSendError> {
    let message = build_message(from, to, subject, html_body, text_body, attachment)?;

    mailer
        .send(&message)
        .map_err(|e| EmailSendError::SmtpError(e))?;

    Ok(())
}

fn build_message(
    from: Mailbox,
    to: String,
    subject: String,
    html_body: String,
    text_body: String,
    attachment: Option<EmailAttachment>,
) -> Result<Message, EmailSendError> {
    let to: Mailbox = to
        .parse()
        .map_err(|e: AddressError| EmailSendError::AddressError(e.to_string()))?;

    let body = MultiPart::alternative_plain_html(text_body, html_body);
    let body = match attachment {
        None => body,
        Some(attachment) => {
            let content_type = ContentType::parse(&attachment.content_type)
                .map_err(|e| EmailSendError::AttachmentError(e.to_string()))?;
            MultiPart::mixed().multipart(body).singlepart(
                Attachment::new(attachment.file_name).body(attachment.data, content_type),
            )
        }
    };

    Message::builder()
        .to(to)
        .from(from)
        .subject(subject)
        .multipart(body)
        .map_err(|e| EmailSendError::MessageBuildError(e))
}

#[cfg(test)]
mod test {
    use super::*;

    fn build(attachment: Option<EmailAttachment>) -> Result<String, EmailSendError> {
        let message = build_message(
            "no-reply@msupply.foundation".parse().unwrap(),
            "someone@example.com".to_string(),
            "Monthly stock report".to_string(),
            "<p>Report attached</p>".to_string(),
            "Report attached".to_string(),
            attachment,
        )?;
        Ok(String::from_utf8(message.formatted()).unwrap())
    }

    #[test]
    fn test_message_without_attachment() {
        let email = build(None).unwrap();
        assert!(email.contains("multipart/alternative"));
        assert!(!email.contains("multipart/mixed"));
    }

    #[test]
    fn test_message_with_attachment() {
        let email = build(Some(EmailAttachment {
            file_name: "Monthly stock report - 2026-12-01.xlsx".to_string(),
            content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                .to_string(),
            data: vec![0x50, 0x4b, 0x03, 0x04],
        }))
        .unwrap();
        assert!(email.contains("multipart/mixed"));
        assert!(email.contains("multipart/alternative"));
        assert!(email.contains("Report attached"));
        assert!(email.contains("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"));
        assert!(email.contains("Monthly stock report - 2026-12-01.xlsx"));
        assert!(email.contains("Content-Disposition: attachment"));
    }

    #[test]
    fn test_bad_content_type_is_permanent() {
        let result = build(Some(EmailAttachment {
            file_name: "x.xlsx".to_string(),
            content_type: "not a content type".to_string(),
            data: vec![],
        }));
        match result {
            Err(e @ EmailSendError::AttachmentError(_)) => assert!(e.is_permanent()),
            other => panic!("Expected an attachment error, got {:?}", other.map(|_| ())),
        }
    }
}
