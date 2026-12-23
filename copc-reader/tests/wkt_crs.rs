use std::fs::File;
use std::path::{Path, PathBuf};

use copc_core::NeverCancel;
use copc_reader::{CopcFile, CopcRangeReader};
use copc_writer::{convert_las_to_copc_streaming, CopcWriterParams};

const WGS84_WKT: &str = "GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433],AUTHORITY[\"EPSG\",\"4326\"]]";
const NAD83_WKT: &str = "GEOGCS[\"NAD83\",DATUM[\"North_American_Datum_1983\",SPHEROID[\"GRS 1980\",6378137,298.257222101]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433],AUTHORITY[\"EPSG\",\"4269\"]]";

#[test]
fn wkt_crs_vlr_is_read_by_both_readers() {
    let dir = tempfile::tempdir().unwrap();
    let copc_path = convert_with_crs_records(dir.path(), Some(WGS84_WKT), None);

    assert_wkt_crs(&copc_path, Some(WGS84_WKT));
}

#[test]
fn wkt_crs_evlr_is_read_by_both_readers() {
    let dir = tempfile::tempdir().unwrap();
    let copc_path = convert_with_crs_records(dir.path(), None, Some(WGS84_WKT));

    // copc info and laszip only, so the WKT can only come from the EVLRs
    let header = *CopcFile::open(&copc_path).unwrap().header();
    assert_eq!(2, header.number_of_vlrs);
    assert_eq!(2, header.number_of_evlrs);
    assert_wkt_crs(&copc_path, Some(WGS84_WKT));
}

#[test]
fn wkt_crs_vlr_takes_precedence_over_evlr() {
    let dir = tempfile::tempdir().unwrap();
    let copc_path = convert_with_crs_records(dir.path(), Some(WGS84_WKT), Some(NAD83_WKT));

    assert_wkt_crs(&copc_path, Some(WGS84_WKT));
}

#[test]
fn empty_wkt_crs_record_reads_as_none() {
    let dir = tempfile::tempdir().unwrap();
    let copc_path = convert_with_crs_records(dir.path(), None, None);

    // copc-writer backs the LAS 1.4 WKT bit with an empty WKT CRS VLR
    let header = *CopcFile::open(&copc_path).unwrap().header();
    assert_eq!(3, header.number_of_vlrs);
    assert_wkt_crs(&copc_path, None);
}

fn assert_wkt_crs(copc_path: &Path, expected: Option<&str>) {
    let expected = expected.map(str::as_bytes);
    let file = CopcFile::open(copc_path).unwrap();
    assert_eq!(expected, file.wkt_crs(), "CopcFile");
    let ranged = CopcRangeReader::open(File::open(copc_path).unwrap()).unwrap();
    assert_eq!(expected, ranged.wkt_crs(), "CopcRangeReader");
}

fn convert_with_crs_records(dir: &Path, vlr_wkt: Option<&str>, evlr_wkt: Option<&str>) -> PathBuf {
    let las_path = dir.join("source.las");
    let copc_path = dir.join("converted.copc.laz");
    let spill_dir = dir.join("spill");
    std::fs::create_dir(&spill_dir).unwrap();

    let mut builder = las::Builder::from((1, 4));
    builder.has_wkt_crs = true;
    builder.point_format = las::point::Format::new(6).unwrap();
    builder.vlrs.extend(vlr_wkt.map(wkt_crs_record));
    builder.evlrs.extend(evlr_wkt.map(wkt_crs_record));
    let mut writer = las::Writer::from_path(&las_path, builder.into_header().unwrap()).unwrap();
    writer
        .write_point(las::Point {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            return_number: 1,
            number_of_returns: 1,
            gps_time: Some(1.0),
            ..Default::default()
        })
        .unwrap();
    writer.close().unwrap();

    convert_las_to_copc_streaming(
        &las_path,
        &copc_path,
        &CopcWriterParams::default(),
        &spill_dir,
        &NeverCancel,
    )
    .unwrap();
    copc_path
}

fn wkt_crs_record(wkt: &str) -> las::Vlr {
    let mut data = wkt.as_bytes().to_vec();
    data.push(0);
    las::Vlr {
        user_id: "LASF_Projection".to_string(),
        record_id: 2112,
        description: "OGC WKT CRS".to_string(),
        data,
    }
}
