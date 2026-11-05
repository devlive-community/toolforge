use super::*;
use serde_json::json;

fn parse_one(address: &str) -> Entry {
    parse(Args {
        addresses: vec![address.into()],
        limit: None,
    })
    .unwrap()
    .entries
    .remove(0)
}

#[test]
fn municipality_full_form() {
    let entry = parse_one("北京市朝阳区望京街道阜通东大街6号");
    assert_eq!(entry.province, "北京市");
    assert_eq!(entry.city, "北京市");
    assert_eq!(entry.district, "朝阳区");
    assert_eq!(entry.street, "望京街道");
    assert_eq!(entry.detail, "阜通东大街6号");
    assert!(entry.matched);
}

#[test]
fn municipality_short_form() {
    // 缺省 "市" 后缀
    let entry = parse_one("北京朝阳区大屯路");
    assert_eq!(entry.province, "北京市");
    assert_eq!(entry.district, "朝阳区");
    assert_eq!(entry.detail, "大屯路");
    assert!(entry.matched);
}

#[test]
fn province_city_district_full() {
    let entry = parse_one("广东省广州市天河区珠江新城华夏路10号");
    assert_eq!(entry.province, "广东省");
    assert_eq!(entry.city, "广州市");
    assert_eq!(entry.district, "天河区");
    assert_eq!(entry.detail, "珠江新城华夏路10号");
    assert!(entry.matched);
}

#[test]
fn suffixes_omitted() {
    // 省市区后缀全部省略
    let entry = parse_one("广东广州天河珠江新城");
    assert_eq!(entry.province, "广东省");
    assert_eq!(entry.city, "广州市");
    assert_eq!(entry.district, "天河区");
    assert!(entry.detail.contains("珠江新城"));
    assert!(entry.matched);
}

#[test]
fn district_only_unknown_province_rejected() {
    // 区名不在已知省内：不猜省，matched=false，文本留在 unmatched
    let entry = parse_one("中关村大街27号");
    assert!(!entry.matched);
    assert_eq!(entry.province, "");
    assert!(entry.unmatched.contains("中关村"));
}

#[test]
fn shanghai_pudong() {
    let entry = parse_one("上海市浦东新区世纪大道100号");
    assert_eq!(entry.province, "上海市");
    assert_eq!(entry.district, "浦东新区");
    assert_eq!(entry.detail, "世纪大道100号");
}

#[test]
fn town_suffix_extracted() {
    let entry = parse_one("浙江省杭州市西湖区转塘街道美院南路");
    assert_eq!(entry.province, "浙江省");
    assert_eq!(entry.city, "杭州市");
    assert_eq!(entry.district, "西湖区");
    assert_eq!(entry.street, "转塘街道");
    assert_eq!(entry.detail, "美院南路");
}

#[test]
fn batch_parse_preserves_order_and_counts() {
    let out = parse(Args {
        addresses: vec![
            "北京市海淀区中关村大街27号".into(),
            "广东深圳南山科技园".into(),
            "".into(),
        ],
        limit: None,
    })
    .unwrap();
    assert_eq!(out.total, 2);
    assert_eq!(out.matched, 2);
    assert_eq!(out.entries[0].district, "海淀区");
    assert_eq!(out.entries[1].city, "深圳市");
}

#[test]
fn empty_list_rejected() {
    assert!(
        parse(Args {
            addresses: vec!["".into(), "  ".into()],
            limit: None,
        })
        .is_err()
    );
}

#[test]
fn corpus_covers_municipalities_and_provinces() {
    assert_eq!(DIVISIONS.len(), 12);
    // 四个直辖市都在
    for municipality in ["北京市", "上海市", "天津市", "重庆市"] {
        assert!(DIVISIONS.iter().any(|(name, _)| *name == municipality));
    }
}

#[test]
fn dispatches_via_plugin() {
    let tool = AddressParser::default();
    let out = tool
        .call(
            "parse",
            json!({"addresses": ["上海市静安区南京西路1266号"]}),
        )
        .unwrap();
    assert_eq!(out["matched"], 1);
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&AddressParser::default()).unwrap();
    assert_eq!(checked, 1);
}
