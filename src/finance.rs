use crate::{Error, Result};

pub fn trade_profit(purchase: i64, sale: i64, expenses: i64) -> Result<i64> {
    if [purchase, sale, expenses]
        .into_iter()
        .any(|amount| amount < 0)
    {
        return Err(Error::InvalidEntry);
    }
    let cost = purchase.checked_add(expenses).ok_or(Error::Overflow)?;
    sale.checked_sub(cost).ok_or(Error::Overflow)
}

pub fn farm_hourly(net_earnings: i64, active_seconds: u64) -> Result<Option<i64>> {
    if active_seconds == 0 {
        return Ok(None);
    }
    let rate = i128::from(net_earnings) * 3600 / i128::from(active_seconds);
    Ok(Some(i64::try_from(rate).map_err(|_| Error::Overflow)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_trade_profit() -> Result<()> {
        assert_eq!(trade_profit(1_500_000, 1_850_000, 25_000)?, 325_000);
        Ok(())
    }

    #[test]
    fn required_hourly_rate() -> Result<()> {
        assert_eq!(farm_hourly(380_000, 9_000)?, Some(152_000));
        assert_eq!(farm_hourly(0, 0)?, None);
        Ok(())
    }
}
