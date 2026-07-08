use async_trait::async_trait;
use sqlx::PgPool;

use crate::models::{BrandCount, Product, ProductStats};
use crate::{CategoryService, ProductError, ProductRepo};

/// Implementare PostgreSQL a trait-ului `ProductRepo`
pub struct PgProductRepo {
    pool: PgPool,
    categories: Box<dyn CategoryService>,
}

impl PgProductRepo {
    pub fn new(pool: PgPool, categories: Box<dyn CategoryService>) -> Self {
        Self { pool, categories }
    }
}

#[async_trait]
impl ProductRepo for PgProductRepo {
    async fn migrate(&self) -> Result<(), ProductError> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS products (
                id SERIAL PRIMARY KEY,
                brand TEXT NOT NULL,
                name TEXT NOT NULL,
                slug TEXT UNIQUE NOT NULL,
                category_id INTEGER NOT NULL,
                release_year INTEGER,
                specs JSONB NOT NULL DEFAULT '{}',
                price_new INTEGER,
                affiliate_url TEXT,
                image_url TEXT,
                created_at TIMESTAMPTZ DEFAULT NOW()
            );
            CREATE INDEX IF NOT EXISTS idx_products_brand ON products(brand);
            CREATE INDEX IF NOT EXISTS idx_products_slug ON products(slug);
            CREATE INDEX IF NOT EXISTS idx_products_category ON products(category_id);
            "#
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_products(
        &self,
        brand: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<Product>, i64), ProductError> {
        let offset = (page - 1) * per_page;

        let (products, total): (Vec<Product>, i64) = if let Some(b) = brand {
            let products = sqlx::query_as::<_, Product>(
                r#"
                SELECT id, brand, name, slug, category_id, release_year,
                       specs, price_new, affiliate_url, image_url, created_at
                FROM products
                WHERE brand = $1
                ORDER BY release_year DESC, name ASC
                LIMIT $2 OFFSET $3
                "#
            )
            .bind(b)
            .bind(per_page)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;

            let total: i64 =
                sqlx::query_scalar::<_, Option<i64>>("SELECT COUNT(*) FROM products WHERE brand = $1")
                    .bind(b)
                    .fetch_one(&self.pool)
                    .await?
                    .unwrap_or(0);

            (products, total)
        } else {
            let products = sqlx::query_as::<_, Product>(
                r#"
                SELECT id, brand, name, slug, category_id, release_year,
                       specs, price_new, affiliate_url, image_url, created_at
                FROM products
                ORDER BY release_year DESC, brand, name ASC
                LIMIT $1 OFFSET $2
                "#
            )
            .bind(per_page)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;

            let total: i64 =
                sqlx::query_scalar::<_, Option<i64>>("SELECT COUNT(*) FROM products")
                    .fetch_one(&self.pool)
                    .await?
                    .unwrap_or(0);

            (products, total)
        };

        Ok((products, total))
    }

    async fn get_by_slug(&self, slug: &str) -> Result<Option<Product>, ProductError> {
        let product = sqlx::query_as::<_, Product>(
            r#"
            SELECT id, brand, name, slug, category_id, release_year,
                   specs, price_new, affiliate_url, image_url, created_at
            FROM products
            WHERE slug = $1
            "#
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await?;
        Ok(product)
    }

    async fn get_stats(&self) -> Result<ProductStats, ProductError> {
        let total: i64 =
            sqlx::query_scalar::<_, Option<i64>>("SELECT COUNT(*) FROM products")
                .fetch_one(&self.pool)
                .await?
                .unwrap_or(0);

        let brands: Vec<BrandCount> = sqlx::query_as(
            "SELECT brand, COUNT(*) as cnt FROM products GROUP BY brand ORDER BY cnt DESC"
        )
        .fetch_all(&self.pool)
        .await?;

        let full_specs: i64 =
            sqlx::query_scalar::<_, Option<i64>>("SELECT COUNT(*) FROM products WHERE specs ? 'cpu'")
                .fetch_one(&self.pool)
                .await?
                .unwrap_or(0);

        let with_images: i64 =
            sqlx::query_scalar::<_, Option<i64>>("SELECT COUNT(*) FROM products WHERE image_url IS NOT NULL")
                .fetch_one(&self.pool)
                .await?
                .unwrap_or(0);

        Ok(ProductStats {
            total,
            brands,
            full_specs,
            with_images,
        })
    }

    async fn get_brands(&self) -> Result<Vec<String>, ProductError> {
        let brands: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT brand FROM products ORDER BY brand"
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(brands)
    }
}
