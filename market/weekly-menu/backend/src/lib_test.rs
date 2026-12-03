use super::*;
use serde_json::json;

fn recipe_json() -> String {
    r#"{"id":"r1","name":"番茄炒蛋","baseServings":2,"ingredients":[
            {"name":"西红柿","amount":300,"unit":"g"},
            {"name":"鸡蛋","amount":3,"unit":"个"},
            {"name":"盐","amount":1,"unit":"适量"}]}"#
        .to_owned()
}

#[test]
fn scales_servings_and_converts_units() {
    let out = scale(ScaleArgs {
        base_servings: 2.0,
        servings: 6.0,
        ingredients: vec![
            "西红柿:300:g".into(),
            "鸡蛋:3:个".into(),
            "盐:1:适量".into(),
        ],
    })
    .unwrap();
    assert_eq!(out.ingredients[0].amount, 900.0);
    assert_eq!(out.ingredients[0].unit, "g", "below 1000g stays in grams");
    assert_eq!(out.ingredients[1].amount, 9.0);
    assert_eq!(out.ingredients[1].unit, "个");
    let salt = out
        .ingredients
        .iter()
        .find(|i| i.as_is)
        .expect("salt stays as-is");
    assert_eq!(salt.name, "盐");
    assert_eq!(salt.unit, "适量");
}

#[test]
fn rejects_bad_servings() {
    let err = scale(ScaleArgs {
        base_servings: 0.0,
        servings: 4.0,
        ingredients: vec![],
    })
    .unwrap_err();
    assert_eq!(err.code, "menu.bad_servings");
    let err = scale(ScaleArgs {
        base_servings: 2.0,
        servings: -1.0,
        ingredients: vec![],
    })
    .unwrap_err();
    assert_eq!(err.code, "menu.bad_servings");
}

#[test]
fn shopping_merges_same_ingredient_across_meals() {
    let menu = vec!["r1:2".into(), "r1:4".into()];
    let out = shopping(ShoppingArgs {
        menu,
        recipes: vec![recipe_json()],
    })
    .unwrap();
    assert_eq!(out.meals, 2);
    let tomato = out.items.iter().find(|i| i.name == "西红柿").unwrap();
    assert!((tomato.amount - 900.0).abs() < 0.01, "300×1 + 300×2 = 900g");
    assert_eq!(tomato.unit, "g");
    assert_eq!(tomato.from, vec!["番茄炒蛋".to_string()]);
    assert!(out.items.iter().any(|i| i.name == "盐" && i.as_is));
}

#[test]
fn shopping_rejects_unknown_recipe() {
    let err = shopping(ShoppingArgs {
        menu: vec!["nope:2".into()],
        recipes: vec![recipe_json()],
    })
    .unwrap_err();
    assert_eq!(err.code, "menu.unknown_recipe");
}

#[test]
fn dispatches_via_plugin() {
    let out = WeeklyMenu::default()
        .call(
            "scale",
            json!({"baseServings": 2, "servings": 4, "ingredients": ["米:200:g"]}),
        )
        .unwrap();
    assert_eq!(out["ingredients"][0]["amount"], 400.0);
    assert_eq!(
        WeeklyMenu::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&WeeklyMenu::default()).unwrap();
    assert_eq!(checked, 2);
}
