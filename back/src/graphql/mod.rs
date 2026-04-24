pub mod mutation;
pub mod query;
pub mod types;

use async_graphql::{EmptySubscription, Schema};
use mutation::MutationRoot;
use query::QueryRoot;

pub type SentinelSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub fn build_schema(state: crate::AppState) -> SentinelSchema {
    Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .data(state)
        .finish()
}

pub fn build_schema_placeholder() -> SentinelSchema {
    Schema::build(QueryRoot, MutationRoot, EmptySubscription).finish()
}
