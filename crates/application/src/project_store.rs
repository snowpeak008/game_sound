use std::{
    fmt::{Display, Formatter},
    ops::Deref,
};

use timbre_domain::{ProjectDocument, ProjectRevision};

/// A project-document snapshot that has passed both the domain validator and every
/// application-owned reserved-extension validator.
///
/// The wrapped document is deliberately private.  This prevents an adapter (or a
/// caller holding raw JSON) from using the persistence port to smuggle an invalid
/// `timbre.*` extension past the application aggregate boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedProjectDocument {
    document: ProjectDocument,
}

impl ValidatedProjectDocument {
    /// Validates a raw document before it can cross the persistence boundary.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid domain document or a malformed/unsafe known
    /// application extension. Unknown extensions intentionally remain extensible.
    pub fn new(document: ProjectDocument) -> Result<Self, ProjectDocumentStoreError> {
        document.validate().map_err(|error| {
            ProjectDocumentStoreError::new(format!("validate project document: {error}"))
        })?;
        crate::music_arrangement::validate_known_project_extensions(&document).map_err(
            |error| {
                ProjectDocumentStoreError::new(format!("validate known project extension: {error}"))
            },
        )?;
        crate::generation::validate_known_generation_extension(&document).map_err(|error| {
            ProjectDocumentStoreError::new(format!("validate known generation extension: {error}"))
        })?;
        crate::sfx_candidate_review::validate_known_sfx_review_extension(&document).map_err(
            |error| {
                ProjectDocumentStoreError::new(format!(
                    "validate known SFX review extension: {error}"
                ))
            },
        )?;
        crate::sfx_postproduction::validate_known_sfx_postproduction_extension(&document).map_err(
            |error| {
                ProjectDocumentStoreError::new(format!(
                    "validate known SFX post-production extension: {error}"
                ))
            },
        )?;
        crate::system_interaction_candidate_review::validate_known_system_interaction_reviewed_asset_extension(&document)
            .map_err(|error| {
                ProjectDocumentStoreError::new(format!(
                    "validate known system interaction reviewed asset extension: {error}"
                ))
            })?;
        Ok(Self { document })
    }

    #[must_use]
    pub fn document(&self) -> &ProjectDocument {
        &self.document
    }

    #[must_use]
    pub fn revision(&self) -> ProjectRevision {
        self.document.revision()
    }

    #[must_use]
    pub fn into_document(self) -> ProjectDocument {
        self.document
    }
}

impl Deref for ValidatedProjectDocument {
    type Target = ProjectDocument;

    fn deref(&self) -> &Self::Target {
        self.document()
    }
}

/// Persistence boundary for the authoritative project document.
pub trait ProjectDocumentStorePort: Send + Sync {
    /// Loads the current document, creating an empty in-memory document when none exists.
    ///
    /// # Errors
    ///
    /// Returns a classified storage error when the document cannot be read or validated.
    fn load(&self) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError>;

    /// Atomically commits `document` only when the current persisted revision equals
    /// `expected_revision`.
    ///
    /// Implementations must provide a real compare-and-swap boundary. In particular, this trait
    /// deliberately has no `load`/`save` default implementation: a weak adapter would silently
    /// reintroduce stale-write loss between generation checkpoints and arrangement persistence.
    ///
    /// # Errors
    ///
    /// Returns an I/O or validation error only for an unsuccessful storage operation. Revision
    /// contention is represented by [`ProjectDocumentStoreCasOutcome::Conflict`].
    fn compare_and_swap(
        &self,
        expected_revision: ProjectRevision,
        document: &ValidatedProjectDocument,
    ) -> Result<ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError>;
}

/// The result of one object-safe ProjectDocument compare-and-swap attempt.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectDocumentStoreCasOutcome {
    /// The supplied document was durably committed.
    Applied { document: ValidatedProjectDocument },
    /// Another writer advanced the document; retry from this exact current snapshot.
    Conflict { current: ValidatedProjectDocument },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDocumentStoreError {
    message: String,
}

impl ProjectDocumentStoreError {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl Display for ProjectDocumentStoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ProjectDocumentStoreError {}
