use sqlx::PgPool;

/// Can `client_id` see this sensor? Its site's org must be one of the client's orgs or a descendant.
/// Unknown sensor and invisible sensor both return false — callers answer 404 either way.
pub async fn sensor_visible(
    pool: &PgPool,
    client_id: &str,
    sensor_id: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        WITH RECURSIVE visible_orgs AS (
            SELECT organization_id AS id FROM client_organizations WHERE client_id = $1
            UNION
            SELECT o.id FROM organizations o JOIN visible_orgs v ON o.parent_id = v.id
        )
        SELECT EXISTS (
            SELECT 1
            FROM sensors s
            JOIN sites si ON si.id = s.site_id
            JOIN visible_orgs v ON v.id = si.organization_id
            WHERE s.id = $2
        ) AS "visible!"
        "#,
        client_id,
        sensor_id
    )
    .fetch_one(pool)
    .await
}

pub async fn site_visible(
    pool: &PgPool,
    client_id: &str,
    site_id: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        WITH RECURSIVE visible_orgs AS (
            SELECT organization_id AS id FROM client_organizations WHERE client_id = $1
            UNION
            SELECT o.id FROM organizations o JOIN visible_orgs v ON o.parent_id = v.id
        )
        SELECT EXISTS (
            SELECT 1
            FROM sites s
            JOIN visible_orgs v ON v.id = s.organization_id
            WHERE s.id = $2
        ) AS "visible!"
        "#,
        client_id,
        site_id
    )
    .fetch_one(pool)
    .await
}
