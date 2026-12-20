use super::*;
use pyo3::exceptions::PyValueError;

#[test]
fn position_and_frame_failures_stop_at_the_first_observation() {
    use std::cell::Cell;
    assert_eq!(
        positions(10, || -> Result<bool, ()> { panic!("old Python") }),
        Ok(false)
    );
    assert_eq!(positions(11, || Err("probe")), Err("probe"));
    for (rows, expected) in [
        (
            [Ok(false), Err("position"), Ok(true)],
            Some(Err("position")),
        ),
        ([Ok(false), Ok(true), Err("late")], Some(Ok(true))),
        ([Ok(false); 3], None),
    ] {
        assert_eq!(rows.into_iter().find_map(position_row), expected);
    }
    assert_eq!(Site::CloseOutput.frames(13)[0].expression, "");
    assert_eq!(
        Site::CloseOutput.frames(14)[0].expression,
        r#"open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8")"#
    );
    for fail in 0..=4 {
        let count = Cell::new(0);
        let result = append_frames(Site::BaseType.frames(14), |_| {
            let i = count.replace(count.get() + 1);
            if i == fail { Err(i) } else { Ok(()) }
        });
        assert_eq!(count.get(), (fail + 1).min(4));
        assert_eq!(result.err(), (fail < 4).then_some(fail));
    }
}

#[test]
fn archive_failure_preserves_traceback_locations_and_sink_errors() {
    use Site::*;
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let redirect = py.import("contextlib")?.getattr("redirect_stderr")?;
        let render = |site: Site, closed: bool| -> PyResult<String> {
            let sink = py.import("io")?.getattr("StringIO")?.call0()?;
            if closed {
                sink.call_method0("close")?;
            }
            let guard = redirect.call1((&sink,))?;
            guard.call_method0("__enter__")?;
            let result = ArchiveFailure {
                error: PyValueError::new_err("bad input"),
                site,
            }
            .display(py, Path::new("ci/archive-context.py"));
            guard.call_method1("__exit__", (py.None(), py.None(), py.None()))?;
            result?;
            sink.call_method0("getvalue")?.extract()
        };
        for (site, lines) in [
            (Input, &[9][..]),
            (Encode, &[9]),
            (Decode, &[10, 59]),
            (Rejected, &[10, 72]),
            (Schema, &[10, 71, 62]),
            (Operation, &[10, 71, 63]),
            (Base, &[10, 71, 64]),
            (BaseType, &[10, 71, 64, 54]),
            (Candidate, &[10, 71, 65]),
            (CandidateType, &[10, 71, 65, 54]),
            (Tip, &[10, 71, 66]),
            (WriteContext, &[11]),
            (OutputVariable, &[12]),
            (OpenOutput, &[12]),
            (CloseOutput, &[12]),
            (Publish, &[13]),
            (PrintDigest, &[14]),
        ] {
            let text = render(site, false)?;
            let frames: Vec<_> = text
                .lines()
                .filter(|line| line.contains("File \""))
                .collect();
            assert_eq!(frames.len(), lines.len(), "{text}");
            for (i, number) in lines.iter().enumerate() {
                let source = if i == 0 {
                    "archive-context.py"
                } else {
                    "host_decisions.py"
                };
                assert!(
                    frames[i].contains(&format!("ci/{source}\", line {number},")),
                    "{text}"
                );
            }
            assert!(text.ends_with("ValueError: bad input\n"), "{text}");
        }
        assert!(
            render(Publish, true)
                .unwrap_err()
                .is_instance_of::<PyValueError>(py)
        );
        Ok(())
    })
    .unwrap();
}
