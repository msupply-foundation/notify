use repository::{
    EqualFilter, NotificationType, RecipientFilter, RecipientRepository, RecipientRow,
    RecipientRowRepository, RepositoryError, StorageConnection, StringFilter,
};

pub fn check_recipient_exists(
    id: &str,
    connection: &StorageConnection,
) -> Result<Option<RecipientRow>, RepositoryError> {
    RecipientRowRepository::new(connection).find_one_by_id(id)
}

pub fn check_recipient_does_not_exist(
    id: &str,
    connection: &StorageConnection,
) -> Result<bool, RepositoryError> {
    let recipient = check_recipient_exists(id, connection)?;

    Ok(recipient.is_none())
}

pub fn check_to_address_is_unique(
    id: &str,
    to_address: Option<String>,
    notification_type: NotificationType,
    connection: &StorageConnection,
) -> Result<bool, RepositoryError> {
    match to_address {
        None => Ok(true),
        Some(to_address) => {
            let recipients = RecipientRepository::new(connection).query_by_filter(
                RecipientFilter::new()
                    .to_address(StringFilter::equal_to(&to_address.trim().to_lowercase()))
                    .notification_type(NotificationType::equal_to(notification_type))
                    .id(EqualFilter::not_equal_to(id)),
            )?;

            Ok(recipients.is_empty())
        }
    }
}

/// Email recipients need an address the email sender accepts
pub fn check_email_address(
    to_address: &str,
    notification_type: &NotificationType,
) -> Result<(), super::ModifyRecipientError> {
    if *notification_type != NotificationType::Email {
        return Ok(());
    }
    to_address
        .trim()
        .parse::<lettre::Address>()
        .map(|_| ())
        .map_err(|_| {
            super::ModifyRecipientError::InvalidEmailAddress(format!(
                "\"{}\" isn't a valid email address",
                to_address.trim()
            ))
        })
}

#[cfg(test)]
mod email_tests {
    use super::*;

    #[test]
    fn test_check_email_address() {
        let email = NotificationType::Email;
        assert!(check_email_address("ana@example.org", &email).is_ok());
        assert!(check_email_address(" ana@example.org ", &email).is_ok());
        assert!(check_email_address("ana@example", &email).is_ok()); // what the sender accepts
        assert!(check_email_address("ana example.org", &email).is_err());
        assert!(check_email_address("ana@", &email).is_err());
        assert!(check_email_address("", &email).is_err());
        // Telegram chat ids aren't email addresses
        assert!(check_email_address("-1001234567890", &NotificationType::Telegram).is_ok());
    }
}
