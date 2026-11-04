//! 菜谱与一周菜单后端：份数缩放（含 g/kg、ml/L 同维换算）、一周菜单结构与
//! 购物清单合并（同名同单位合计；适量等原文保留）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct WeeklyMenu {
    manifest: Manifest,
}

impl Default for WeeklyMenu {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for WeeklyMenu {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "scale" => to_value(scale(parse_args(args)?)?),
            "shopping" => to_value(shopping(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(WeeklyMenu);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScaleArgs {
    /// 基础份数
    pub base_servings: f64,
    /// 目标份数
    pub servings: f64,
    /// 食材："名称:数量:单位"
    pub ingredients: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ingredient {
    pub name: String,
    pub amount: f64,
    pub unit: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScaledIngredient {
    pub name: String,
    pub amount: f64,
    pub unit: String,
    /// true 表示「适量/少许」原文保留，不乘倍数
    pub as_is: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScaleOutput {
    pub servings: f64,
    pub ingredients: Vec<ScaledIngredient>,
}

const VAGUE: &[&str] = &["适量", "少许", "若干", "as needed"];

/// 缩放：数量乘倍数；同维单位换算为可读形式；适量保留
pub fn scale(args: ScaleArgs) -> PluginResult<ScaleOutput> {
    if !args.base_servings.is_finite()
        || args.base_servings <= 0.0
        || !args.servings.is_finite()
        || args.servings <= 0.0
    {
        return Err(PluginError::new("menu.bad_servings"));
    }
    let factor = args.servings / args.base_servings;
    let mut ingredients = Vec::new();
    for (index, text) in args.ingredients.iter().enumerate() {
        let parts: Vec<&str> = text.split(':').map(str::trim).collect();
        if parts.len() < 2 || parts[0].is_empty() {
            return Err(PluginError::new("menu.bad_ingredient").with("index", index as u64));
        }
        let name = parts[0].to_owned();
        let unit = parts.get(2).copied().unwrap_or("适量");
        if VAGUE.contains(&unit) {
            ingredients.push(ScaledIngredient {
                name,
                amount: 0.0,
                unit: unit.to_owned(),
                as_is: true,
            });
            continue;
        }
        let Ok(base) = parts[1].parse::<f64>() else {
            return Err(PluginError::new("menu.bad_ingredient").with("index", index as u64));
        };
        let (amount, unit) = convert(round2(base * factor), unit);
        ingredients.push(ScaledIngredient {
            name,
            amount,
            unit,
            as_is: false,
        });
    }
    Ok(ScaleOutput {
        servings: args.servings,
        ingredients,
    })
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// 同维单位换算（g/kg、ml/L），返回更可读的单位
fn convert(amount: f64, unit: &str) -> (f64, String) {
    match unit {
        "g" if amount >= 1000.0 => (round2(amount / 1000.0), "kg".into()),
        "kg" if amount < 1.0 => (round2(amount * 1000.0), "g".into()),
        "ml" if amount >= 1000.0 => (round2(amount / 1000.0), "L".into()),
        "L" | "l" if amount < 1.0 => (round2(amount * 1000.0), "ml".into()),
        other => (amount, other.to_owned()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealSlot {
    /// 菜谱 id（空 = 留空/外食）
    pub recipe_id: String,
    pub servings: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub base_servings: f64,
    pub ingredients: Vec<Ingredient>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingArgs {
    /// 菜单槽："recipeId:servings"
    pub menu: Vec<String>,
    /// 菜谱 JSON 字符串数组
    pub recipes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingItem {
    pub name: String,
    pub amount: f64,
    pub unit: String,
    /// 来源菜谱名（同名同单位合并）
    pub from: Vec<String>,
    pub as_is: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingOutput {
    pub items: Vec<ShoppingItem>,
    pub meals: usize,
}

/// 购物清单：遍历菜单非空餐次，按份数缩放后同名同单位合计
pub fn shopping(args: ShoppingArgs) -> PluginResult<ShoppingOutput> {
    if args.menu.len() > 21 {
        return Err(PluginError::new("menu.too_many_slots").with("max", 21));
    }
    let recipes: Vec<Recipe> = args
        .recipes
        .iter()
        .map(|text| {
            serde_json::from_str(text)
                .map_err(|e| PluginError::new("menu.bad_recipe_json").with("detail", e.to_string()))
        })
        .collect::<PluginResult<Vec<_>>>()?;
    let mut merged: std::collections::HashMap<(String, String), ShoppingItem> =
        std::collections::HashMap::new();
    let mut meals = 0usize;
    for slot_text in &args.menu {
        let Some((recipe_id, servings_text)) = slot_text.split_once(':') else {
            continue;
        };
        let recipe_id = recipe_id.trim();
        let Some(recipe) = recipes.iter().find(|r| r.id == recipe_id) else {
            return Err(PluginError::new("menu.unknown_recipe").with("id", recipe_id));
        };
        let Ok(servings) = servings_text.trim().parse::<f64>() else {
            continue;
        };
        if !servings.is_finite() || servings <= 0.0 {
            return Err(PluginError::new("menu.bad_servings"));
        }
        meals += 1;
        let factor = servings / recipe.base_servings;
        for ingredient in &recipe.ingredients {
            let vague = VAGUE.contains(&ingredient.unit.as_str()) || ingredient.unit.is_empty();
            let (amount, unit, as_is) = if vague {
                (ingredient.amount, ingredient.unit.clone(), true)
            } else {
                let (amount, unit) = convert(round2(ingredient.amount * factor), &ingredient.unit);
                (amount, unit, false)
            };
            let entry = merged
                .entry((
                    ingredient.name.trim().to_lowercase(),
                    if as_is {
                        ingredient.unit.clone()
                    } else {
                        unit.clone()
                    },
                ))
                .or_insert_with(|| ShoppingItem {
                    name: ingredient.name.trim().to_owned(),
                    amount: 0.0,
                    unit: if vague { ingredient.unit.clone() } else { unit },
                    from: Vec::new(),
                    as_is,
                });
            if !as_is {
                entry.amount += amount;
            }
            if !entry.from.contains(&recipe.name) {
                entry.from.push(recipe.name.clone());
            }
        }
    }
    let mut items: Vec<ShoppingItem> = merged.into_values().collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(ShoppingOutput { items, meals })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
