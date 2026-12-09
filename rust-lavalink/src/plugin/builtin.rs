//! Built-in sources: youtube, soundcloud, twitch, etc.

use crate::error::Result;
use std::collections::HashMap;

/// Built-in plugin registry.
pub struct BuiltinPlugins {
    sources: HashMap<String, String>,
}

impl BuiltinPlugins {
    /// Create a new builtin plugins registry.
    pub fn new() -> Self {
        let mut sources = HashMap::new();
        sources.insert("youtube".to_string(), "YouTube source plugin".to_string());
        sources.insert("soundcloud".to_string(), "SoundCloud source plugin".to_string());
        sources.insert("twitch".to_string(), "Twitch source plugin".to_string());
        sources.insert("http".to_string(), "HTTP stream source plugin".to_string());
        sources.insert("local".to_string(), "Local file source plugin".to_string());

        Self { sources }
    }

    /// Get all built-in source names.
    pub fn sources(&self) -> Vec<String> {
        self.sources.keys().cloned().collect()
    }

    /// Check if a built-in source exists.
    pub fn has_source(&self, name: &str) -> bool {
        self.sources.contains_key(name)
    }

    /// Get source description.
    pub fn get_description(&self, name: &str) -> Option<&str> {
        self.sources.get(name).map(|s| s.as_str())
    }
}

impl Default for BuiltinPlugins {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builtin_plugins() {
        let plugins = BuiltinPlugins::new();
        let sources = plugins.sources();
        assert!(sources.contains(&"youtube".to_string()));
        assert!(sources.contains(&"soundcloud".to_string()));
        assert!(sources.contains(&"twitch".to_string()));
        assert!(sources.contains(&"http".to_string()));
        assert!(sources.contains(&"local".to_string()));

        assert!(plugins.has_source("youtube"));
        assert!(!plugins.has_source("spotify"));

        assert_eq!(plugins.get_description("youtube"), Some("YouTube source plugin"));
    }
}