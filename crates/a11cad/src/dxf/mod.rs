//! DXF 读写模块。
//!
//! 当前实现最小可用的 DXF R12（AC1009）ASCII 子集：
//! 仅 ENTITIES 段中的 LINE / CIRCLE / ARC / POINT 四种图元，
//! 足以支撑「新建 → 保存 → 打开」的文档闭环。
//! 格式依据公开 DXF 规范独立实现，不接触任何 GPL 源码。

use std::path::Path;

use crate::entity::Entity;

/// 从一个 group code / value 序列中取指定 code 的浮点值。
fn fval(pairs: &[(i32, String)], code: i32) -> Option<f64> {
    pairs
        .iter()
        .find(|(c, _)| *c == code)
        .and_then(|(_, v)| v.trim().parse::<f64>().ok())
}

/// 读取 DXF 文件的 ENTITIES 段，解析为图元列表。
pub fn read<P: AsRef<Path>>(path: P) -> Result<Vec<Entity>, String> {
    let path = path.as_ref();
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读取 DXF 失败（{}）：{e}", path.display()))?;

    // DXF 是成对的 (group code, value) 文本行。
    let mut lines = text.lines();
    let mut pairs: Vec<(i32, String)> = Vec::new();
    while let Some(code_line) = lines.next() {
        let Some(value_line) = lines.next() else { break };
        if let Ok(code) = code_line.trim().parse::<i32>() {
            pairs.push((code, value_line.trim_end().to_string()));
        }
    }

    // 扫描 ENTITIES 段：0/SECTION → 2/ENTITIES → 实体 → 0/ENDSEC。
    let mut entities = Vec::new();
    let mut in_section = false;
    let mut i = 0;
    while i < pairs.len() {
        let (code, value) = &pairs[i];
        if *code == 0 && value == "SECTION" {
            // 紧跟的 (2, 段名) 决定是否是 ENTITIES 段。
            if let Some((2, name)) = pairs.get(i + 1) {
                in_section = name == "ENTITIES";
            }
            i += 2;
            continue;
        }
        if *code == 0 && value == "ENDSEC" {
            in_section = false;
            i += 1;
            continue;
        }
        if *code == 0 && in_section {
            // 收集该实体的所有 group code，直到下一个 0。
            let kind = value.as_str();
            let mut j = i + 1;
            let mut fields: Vec<(i32, String)> = Vec::new();
            while j < pairs.len() && pairs[j].0 != 0 {
                fields.push(pairs[j].clone());
                j += 1;
            }
            let entity = match kind {
                "LINE" => Some(Entity::Line {
                    x1: fval(&fields, 10).unwrap_or(0.0),
                    y1: fval(&fields, 20).unwrap_or(0.0),
                    x2: fval(&fields, 11).unwrap_or(0.0),
                    y2: fval(&fields, 21).unwrap_or(0.0),
                }),
                "CIRCLE" => Some(Entity::Circle {
                    cx: fval(&fields, 10).unwrap_or(0.0),
                    cy: fval(&fields, 20).unwrap_or(0.0),
                    r: fval(&fields, 40).unwrap_or(0.0),
                }),
                "ARC" => Some(Entity::Arc {
                    cx: fval(&fields, 10).unwrap_or(0.0),
                    cy: fval(&fields, 20).unwrap_or(0.0),
                    r: fval(&fields, 40).unwrap_or(0.0),
                    start: fval(&fields, 50).unwrap_or(0.0),
                    end: fval(&fields, 51).unwrap_or(360.0),
                }),
                "POINT" => Some(Entity::Point {
                    x: fval(&fields, 10).unwrap_or(0.0),
                    y: fval(&fields, 20).unwrap_or(0.0),
                }),
                // 暂不支持的图元跳过，不报错（保证能打开含其他图元的图纸）。
                _ => None,
            };
            if let Some(e) = entity {
                entities.push(e);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    Ok(entities)
}

/// 把图元列表写成最小 DXF R12 文件。
pub fn write<P: AsRef<Path>>(path: P, entities: &[Entity]) -> Result<(), String> {
    let path = path.as_ref();
    let mut out = String::new();
    // HEADER：仅声明版本，便于其他 CAD 识别。
    out.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n");
    // ENTITIES。
    out.push_str("0\nSECTION\n2\nENTITIES\n");
    for e in entities {
        match e {
            Entity::Line { x1, y1, x2, y2 } => {
                out.push_str(&format!(
                    "0\nLINE\n8\n0\n10\n{x1}\n20\n{y1}\n30\n0.0\n11\n{x2}\n21\n{y2}\n31\n0.0\n"
                ));
            }
            Entity::Circle { cx, cy, r } => {
                out.push_str(&format!(
                    "0\nCIRCLE\n8\n0\n10\n{cx}\n20\n{cy}\n30\n0.0\n40\n{r}\n"
                ));
            }
            Entity::Arc { cx, cy, r, start, end } => {
                out.push_str(&format!(
                    "0\nARC\n8\n0\n10\n{cx}\n20\n{cy}\n30\n0.0\n40\n{r}\n50\n{start}\n51\n{end}\n"
                ));
            }
            Entity::Point { x, y } => {
                out.push_str(&format!("0\nPOINT\n8\n0\n10\n{x}\n20\n{y}\n30\n0.0\n"));
            }
        }
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    std::fs::write(path, out)
        .map_err(|e| format!("保存 DXF 失败（{}）：{e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let entities = vec![
            Entity::Line { x1: 0.0, y1: 0.0, x2: 10.0, y2: 5.0 },
            Entity::Circle { cx: 3.0, cy: 4.0, r: 2.0 },
            Entity::Arc { cx: 0.0, cy: 0.0, r: 5.0, start: 10.0, end: 90.0 },
            Entity::Point { x: 1.0, y: 2.0 },
        ];
        let path = std::env::temp_dir().join("a11cad_roundtrip.dxf");
        write(&path, &entities).unwrap();
        let back = read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(back, entities);
    }
}
