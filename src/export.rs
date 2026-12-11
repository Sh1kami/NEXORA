use std::{
    fs::OpenOptions,
    io::{BufWriter, Write},
    path::Path,
};

use crate::{Ledger, Result};

impl Ledger {
    pub fn export_history(&self, server: &str, path: &Path) -> Result<()> {
        let file = OpenOptions::new().create_new(true).write(true).open(path)?;
        let mut output = BufWriter::new(file);
        output.write_all(b"\xef\xbb\xbf")?;
        writeln!(output, "UUID,Сервер,Дата UTC (Unix),Вид,Сумма,Списано со счёта,Зачислено на счёт,Категория,Комментарий,Версия,Сторно")?;
        let mut statement = self.db.prepare(
            "SELECT e.id,e.server,e.date,e.kind,e.amount,COALESCE(d.name,''),COALESCE(c.name,''),
             e.category,e.comment,e.version,e.voided
             FROM entries e LEFT JOIN accounts d ON d.id=e.debit LEFT JOIN accounts c ON c.id=e.credit
             WHERE e.server=?1 ORDER BY e.date,e.rowid",
        )?;
        let mut rows = statement.query([server])?;
        while let Some(row) = rows.next()? {
            let fields = [
                safe(&row.get::<_, String>(0)?),
                safe(&row.get::<_, String>(1)?),
                row.get::<_, i64>(2)?.to_string(),
                row.get::<_, i64>(3)?.to_string(),
                row.get::<_, i64>(4)?.to_string(),
                safe(&row.get::<_, String>(5)?),
                safe(&row.get::<_, String>(6)?),
                safe(&row.get::<_, String>(7)?),
                safe(&row.get::<_, String>(8)?),
                row.get::<_, i64>(9)?.to_string(),
                row.get::<_, i64>(10)?.to_string(),
            ];
            writeln!(output, "{}", fields.join(","))?;
        }
        output.flush()?;
        Ok(())
    }
}

fn safe(value: &str) -> String {
    let dangerous = value.trim_start().starts_with(['=', '+', '-', '@'])
        || value.starts_with(['\t', '\r', '\n']);
    let prefix = if dangerous { "'" } else { "" };
    format!("\"{prefix}{}\"", value.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_fields_and_disables_formulas() {
        assert_eq!(safe("=1+1"), "\"'=1+1\"");
        assert_eq!(safe("счёт \"РП\""), "\"счёт \"\"РП\"\"\"");
        assert_eq!(safe(" \t@formula"), "\"' \t@formula\"");
    }
}
