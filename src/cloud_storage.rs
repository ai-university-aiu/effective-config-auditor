// Import the error helpers - Purpose: Failures become exit code three
use crate::error_model::{error_model_input, error_model_internal, Outcome};
// Import the address parser - Purpose: Split addresses
use crate::location::{location_parse, Location, ParsedLocation, Platform};
// Import the storage traits - Purpose: Same door as local files
use crate::storage::{LocalStorage, Storage};
// Import the open source object store - Purpose: One interface for all three platforms
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::{GcpCredential, GoogleCloudStorageBuilder}, path::Path, ObjectStore, ObjectStoreExt, StaticCredentialProvider};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define the trait called CloudStoreFactory - Purpose: Let tests replace the real platforms
pub trait CloudStoreFactory {
    // Define opening a store for an address - Purpose: One store per container
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the structure called PlatformStores - Purpose: The real platforms with their standard credential search
pub struct PlatformStores;

// Implement the factory - Purpose: One builder per platform
impl CloudStoreFactory for PlatformStores {
    // Define opening - Purpose: Read settings from the standard environment variables
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Name the container - Purpose: Bucket or container
        let container = location.container.clone();
        // Choose by platform - Purpose: The only place a vendor is named
        let store: object_store::Result<Arc<dyn ObjectStore>> = match location.platform {
            // Amazon - Purpose: Environment, profile or attached role
            Platform::Amazon => AmazonS3Builder::from_env().with_bucket_name(container).build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
            // Azure - Purpose: The account comes from the address when it has one
            Platform::Azure => {
                // Start from the environment - Purpose: Standard variables
                let builder = MicrosoftAzureBuilder::from_env().with_container_name(container);
                // Add the account from the address - Purpose: The long form names it
                let builder = match &location.account { Some(account) => builder.with_account(account), None => builder };
                // Build - Purpose: One store
                builder.build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>)
            }
            // Google - Purpose: Honour the standard emulator variable
            Platform::Google => {
                // Start from the environment - Purpose: Standard variables and credential files
                let builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(container);
                // Read the emulator host - Purpose: Absent or blank changes nothing
                let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
                // Conditional block: an emulator is named - Purpose: No real credential is searched for or sent
                let builder = if host.trim().is_empty() { builder } else { builder.with_base_url(&if host.contains("://") { host.trim().to_string() } else { format!("http://{}", host.trim()) }).with_skip_signature(true).with_credentials(Arc::new(StaticCredentialProvider::new(GcpCredential { bearer: "local-emulator-placeholder".to_string() }))) };
                // Build - Purpose: One store
                builder.build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>)
            }
        };
        // Hide the library text - Purpose: It could name a credential file
        store.map_err(|_| error_model_input("the cloud store could not be set up; check the standard credentials and settings of the platform"))
    }
}

// Define the structure called CloudStorage - Purpose: Cloud addresses through the factory and local paths through plain files
pub struct CloudStorage {
    // Field holding the store factory - Purpose: Real or test
    factory: Box<dyn CloudStoreFactory>,
    // Field holding the asynchronous runtime - Purpose: The store library is asynchronous
    runtime: tokio::runtime::Runtime,
}

// Define the methods of CloudStorage - Purpose: Construction and shared steps
impl CloudStorage {
    // Define a function called new with a factory - Purpose: Build the adapter
    pub fn new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build a single threaded runtime with every driver the features give - Purpose: Network and timers
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_internal("the runtime could not start"))?;
        // Return the adapter - Purpose: Done
        Ok(CloudStorage { factory, runtime })
    }
    // Define a function called open with a parsed address - Purpose: Store and object path
    fn open(&self, parsed: &ParsedLocation) -> Outcome<(Arc<dyn ObjectStore>, Path)> {
        // Parse the object path - Purpose: Keep the characters as written
        let path = Path::parse(&parsed.path).map_err(|_| error_model_input("the object path is not valid"))?;
        // Return both - Purpose: Ready for a request
        Ok((self.factory.cloud_storage_open_store(parsed)?, path))
    }
}

// Implement the storage trait - Purpose: The same door for every platform
impl Storage for CloudStorage {
    // Define reading - Purpose: Check the size before reading
    fn storage_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Send local paths to plain files - Purpose: Identical behaviour
        let Location::Cloud(parsed) = location_parse(location)? else { return LocalStorage.storage_read(location, limit) };
        // Open the store - Purpose: By platform
        let (store, path) = self.open(&parsed)?;
        // Ask for the size first - Purpose: An oversized object is never downloaded
        let size = self.runtime.block_on(store.head(&path)).map_err(|_| error_model_input(&format!("cannot read {location}")))?.size;
        // Refuse oversize - Purpose: The same limit as local files
        if size > limit { return Err(error_model_input(&format!("{location} is larger than the limit of {limit} bytes"))); }
        // Download - Purpose: The library error text is not copied
        let bytes = self.runtime.block_on(async { store.get(&path).await?.bytes().await }).map_err(|_| error_model_input(&format!("cannot read {location}")))?;
        // Refuse an object that grew meanwhile - Purpose: The limit still holds
        if bytes.len() as u64 > limit { return Err(error_model_input(&format!("{location} is larger than the limit of {limit} bytes"))); }
        // Return the bytes - Purpose: Done
        Ok(bytes.to_vec())
    }
    // Define writing - Purpose: Save the report
    fn storage_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Send local paths to plain files - Purpose: Identical behaviour
        let Location::Cloud(parsed) = location_parse(location)? else { return LocalStorage.storage_write(location, bytes) };
        // Open the store - Purpose: By platform
        let (store, path) = self.open(&parsed)?;
        // Upload - Purpose: One object
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|_| error_model_input(&format!("cannot write {location}")))
    }
}
