use std::env;
use time::PlainDateTime;
use time::SignedDuration;
use time::error::Parse;
use time::macros::format_description;

/*
Your task is to determine the date and time one gigasecond after a certain date.
A gigasecond is one thousand million seconds. That is a one with nine zeros after it.
If you were born on January 24th, 2015 at 22:00 (10:00:00pm), then you would be a
gigasecond old on October 2nd, 2046 at 23:46:40 (11:46:40pm).
*/

fn main() {
    let input_date: Vec<String> = env::args().collect();
    let result = match input_date.get(1) {
        Some(date) => parse_date(date),
        None => {
            eprintln!("Invalid date, please provide with correct format 'YYYY-MM-DD HH:MM:SS'");
            return;
        }
    };

    match result {
        Ok(date) => {
            println!("date after giga second : {}", after(date));
        }
        Err(e) => {
            eprintln!(
                "Date Parsing error, provide with correct format 'YYYY-MM-DD HH:MM:SS' : {e}"
            );
            return;
        }
    }
}

fn parse_date(date_string: &str) -> Result<PlainDateTime, Parse> {
    let format = format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");
    PlainDateTime::parse(date_string, &format)
}

fn after(start: PlainDateTime) -> PlainDateTime {
    start + SignedDuration::seconds(1_000_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_only_specification_of_time() {
        let start = datetime(2011, 4, 25, 0, 0, 0);
        let actual = after(start);
        let expected = datetime(2043, 1, 1, 1, 46, 40);
        assert_eq!(actual, expected);
    }
    #[test]
    fn second_test_for_date_only_specification_of_time() {
        let start = datetime(1977, 6, 13, 0, 0, 0);
        let actual = after(start);
        let expected = datetime(2009, 2, 19, 1, 46, 40);
        assert_eq!(actual, expected);
    }
    #[test]
    fn third_test_for_date_only_specification_of_time() {
        let start = datetime(1959, 7, 19, 0, 0, 0);
        let actual = after(start);
        let expected = datetime(1991, 3, 27, 1, 46, 40);
        assert_eq!(actual, expected);
    }
    #[test]
    fn full_time_specified() {
        let start = datetime(2015, 1, 24, 22, 0, 0);
        let actual = after(start);
        let expected = datetime(2046, 10, 2, 23, 46, 40);
        assert_eq!(actual, expected);
    }
    #[test]
    fn full_time_with_day_roll_over() {
        let start = datetime(2015, 1, 24, 23, 59, 59);
        let actual = after(start);
        let expected = datetime(2046, 10, 3, 1, 46, 39);
        assert_eq!(actual, expected);
    }
    fn datetime(
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> time::PlainDateTime {
        use time::{Date, PlainDateTime, Time};
        PlainDateTime::new(
            Date::from_calendar_date(year, month.try_into().unwrap(), day).unwrap(),
            Time::from_hms(hour, minute, second).unwrap(),
        )
    }
}
