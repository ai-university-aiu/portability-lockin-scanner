// Import the deserialize traits - Purpose: Build a value while checking it
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the JSON value types - Purpose: The result of a strict read
use serde_json::{Map, Number, Value};

// Set the deepest allowed nesting - Purpose: Refuse structures built to exhaust the stack
pub const STRICT_JSON_DEPTH_LIMIT: usize = 64;

// Define the seed carrying the depth - Purpose: Know how deep the reader is
struct StrictSeed(usize);

// Implement seeded reading - Purpose: Start a visitor at this depth
impl<'de> DeserializeSeed<'de> for StrictSeed {
    // The produced type - Purpose: An ordinary JSON value
    type Value = Value;
    // Define the read step - Purpose: Hand over to the visitor
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        // Visit whatever comes next - Purpose: JSON describes its own type
        deserializer.deserialize_any(self)
    }
}

// Implement the visitor - Purpose: Refuse repeated keys and deep nesting
impl<'de> Visitor<'de> for StrictSeed {
    // The produced type - Purpose: An ordinary JSON value
    type Value = Value;
    // Define the expectation text - Purpose: Required by the trait for messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Write the text - Purpose: Name what is wanted
        formatter.write_str("a JSON value")
    }
    // Accept true or false - Purpose: Keep the value
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        // Return it - Purpose: No check needed
        Ok(Value::Bool(value))
    }
    // Accept a signed number - Purpose: Keep the value
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        // Return it - Purpose: No check needed
        Ok(Value::from(value))
    }
    // Accept an unsigned number - Purpose: Keep the value
    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        // Return it - Purpose: No check needed
        Ok(Value::from(value))
    }
    // Accept a fraction - Purpose: Keep the value
    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        // Return it, or null when not finite - Purpose: JSON has no infinity
        Ok(Number::from_f64(value).map_or(Value::Null, Value::Number))
    }
    // Accept a string - Purpose: Keep the value
    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        // Return a copy - Purpose: The result owns its text
        Ok(Value::String(value.to_string()))
    }
    // Accept null - Purpose: Keep the value
    fn visit_unit<E>(self) -> Result<Value, E> {
        // Return null - Purpose: No check needed
        Ok(Value::Null)
    }
    // Accept a list - Purpose: Check its depth and items
    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Refuse a list past the limit - Purpose: Guard the stack
        if self.0 >= STRICT_JSON_DEPTH_LIMIT {
            // Return the refusal - Purpose: Name the limit
            return Err(A::Error::custom("nesting is deeper than 64 levels"));
        }
        // Start the list - Purpose: Collect the items
        let mut items = Vec::new();
        // Loop over the items - Purpose: Check each one level deeper
        while let Some(item) = access.next_element_seed(StrictSeed(self.0 + 1))? {
            // Keep the item - Purpose: Preserve order
            items.push(item);
        }
        // Return the list - Purpose: Finished
        Ok(Value::Array(items))
    }
    // Accept an object - Purpose: Check depth and repeated keys
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Refuse an object past the limit - Purpose: Guard the stack
        if self.0 >= STRICT_JSON_DEPTH_LIMIT {
            // Return the refusal - Purpose: Name the limit
            return Err(A::Error::custom("nesting is deeper than 64 levels"));
        }
        // Start the object - Purpose: Collect the members
        let mut members = Map::new();
        // Loop over the members - Purpose: Check each key
        while let Some(key) = access.next_key::<String>()? {
            // Read the value one level deeper - Purpose: Check nested content
            let value = access.next_value_seed(StrictSeed(self.0 + 1))?;
            // Refuse a key seen before - Purpose: A repeated key hides one of two meanings
            if members.insert(key.clone(), value).is_some() {
                // Return the refusal - Purpose: Name the key, cut short
                return Err(A::Error::custom(format!("the key {:?} is repeated", key.chars().take(80).collect::<String>())));
            }
        }
        // Return the object - Purpose: Finished
        Ok(Value::Object(members))
    }
}

// Define a function called strict_json_parse - Purpose: Read bytes as JSON with every check
pub fn strict_json_parse(bytes: &[u8]) -> Result<Value, String> {
    // Build the reader - Purpose: Work directly on the bytes
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    // Read one value strictly - Purpose: Apply the checks from the top
    let value = StrictSeed(0).deserialize(&mut reader).map_err(|error| error.to_string())?;
    // Refuse trailing text - Purpose: The file must hold exactly one value
    reader.end().map_err(|error| error.to_string())?;
    // Return the value - Purpose: Hand it to the caller
    Ok(value)
}
