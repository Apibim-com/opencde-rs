use serde::{Deserialize, Serialize};

use crate::{
    Base64,
    validate::{Check, Validate, ValidationError},
};

open_enum! {
    /// Something the user may do with a viewpoint. Viewpoints never change.
    ViewpointAction {
        /// Delete it.
        Delete = "delete",
    }
}

/// A point in the model, in meters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// X
    pub x: f64,
    /// Y
    pub y: f64,
    /// Z
    pub z: f64,
}

/// A direction. It must not be zero.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Direction {
    /// X
    pub x: f64,
    /// Y
    pub y: f64,
    /// Z
    pub z: f64,
}

/// A camera without perspective.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OrthogonalCamera {
    /// Position.
    pub camera_view_point: Point,
    /// Where it looks.
    pub camera_direction: Direction,
    /// What is up.
    pub camera_up_vector: Direction,
    /// Height of the visible area in meters.
    pub view_to_world_scale: f64,
    /// Width of the picture divided by its height.
    pub aspect_ratio: f64,
}

/// A camera with perspective.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PerspectiveCamera {
    /// Position.
    pub camera_view_point: Point,
    /// Where it looks.
    pub camera_direction: Direction,
    /// What is up.
    pub camera_up_vector: Direction,
    /// Vertical angle in degrees.
    pub field_of_view: f64,
    /// Width of the picture divided by its height.
    pub aspect_ratio: f64,
}

/// A line. A point if both ends are the same.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Start.
    pub start_point: Point,
    /// End.
    pub end_point: Point,
}

/// A plane that hides one side of the model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClippingPlane {
    /// A point on the plane.
    pub location: Point,
    /// Points to the hidden side.
    pub direction: Direction,
}

/// Format of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageType {
    /// PNG
    Png,
    /// JPEG
    Jpg,
}

impl ImageType {
    /// Whether the data starts like a picture of this format. This does not prove that the whole file
    /// is valid.
    #[must_use]
    pub fn matches(self, data: &[u8]) -> bool {
        data.starts_with(match self {
            Self::Png => b"\x89PNG\r\n\x1a\n",
            Self::Jpg => b"\xff\xd8\xff",
        })
    }
}

/// Which picture a viewpoint has. The data has its own address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Format.
    pub snapshot_type: ImageType,
}

/// A picture of the view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotCreate {
    /// Format.
    pub snapshot_type: ImageType,
    /// The file.
    pub snapshot_data: Base64,
}

/// A picture inside the model. The data has its own address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bitmap {
    /// Identifier.
    pub guid: String,
    /// Format.
    pub bitmap_type: ImageType,
    /// Center.
    pub location: Point,
    /// Where the front looks.
    pub normal: Direction,
    /// What is up.
    pub up: Direction,
    /// Height in meters.
    pub height: f64,
}

/// A picture to put inside the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BitmapCreate {
    /// Format.
    pub bitmap_type: ImageType,
    /// The file.
    pub bitmap_data: Base64,
    /// Center.
    pub location: Point,
    /// Where the front looks.
    pub normal: Direction,
    /// What is up.
    pub up: Direction,
    /// Height in meters.
    pub height: f64,
}

/// An element of the model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Component {
    /// `GlobalId` in the IFC file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ifc_guid: Option<String>,
    /// Program that created the element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub originating_system: Option<String>,
    /// Identifier in that program. Needed if there is no `GlobalId`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authoring_tool_id: Option<String>,
}

/// Elements with a color.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coloring {
    /// Six hexadecimal digits, or eight if the first two are the opacity.
    pub color: String,
    /// The elements.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub components: Vec<Component>,
}

/// Which elements are visible.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visibility {
    /// Whether elements are visible unless they are in `exceptions`. The specification says that a
    /// missing value means `false`: everything is hidden except the exceptions.
    #[serde(default, deserialize_with = "crate::serde_helpers::flag")]
    pub default_visibility: bool,
    /// Elements that are the opposite.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub exceptions: Option<Vec<Component>>,
    /// Kinds of elements that are usually hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_setup_hints: Option<ViewSetupHints>,
}

/// Whether to show kinds of elements that are usually hidden.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewSetupHints {
    /// Spaces.
    #[serde(default, deserialize_with = "crate::serde_helpers::flag")]
    pub spaces_visible: bool,
    /// Boundaries of spaces.
    #[serde(default, deserialize_with = "crate::serde_helpers::flag")]
    pub space_boundaries_visible: bool,
    /// Openings.
    #[serde(default, deserialize_with = "crate::serde_helpers::flag")]
    pub openings_visible: bool,
}

/// Elements in a view.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Components {
    /// Selected elements.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub selection: Option<Vec<Component>>,
    /// Colored elements.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub coloring: Option<Vec<Coloring>>,
    /// Visible elements. Required by the specification, but optional in its schema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
}

/// A saved view of the model.
///
/// Selected, colored and visible elements have their own addresses: [`Selection`],
/// [`ColoringList`] and [`VisibilityInfo`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Viewpoint {
    /// Position for sorting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<i64>,
    /// Identifier.
    pub guid: String,
    /// Camera without perspective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orthogonal_camera: Option<OrthogonalCamera>,
    /// Camera with perspective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perspective_camera: Option<PerspectiveCamera>,
    /// Lines.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub lines: Option<Vec<Line>>,
    /// Section planes.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub clipping_planes: Option<Vec<ClippingPlane>>,
    /// Pictures inside the model.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub bitmaps: Option<Vec<Bitmap>>,
    /// Picture of the view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Snapshot>,
    /// What the user may do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<ViewpointAuthorization>,
}

/// What the user may do with a viewpoint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewpointAuthorization {
    /// Allowed actions.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub viewpoint_actions: Option<Vec<ViewpointAction>>,
}

/// Request to save a view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewpointCreate {
    /// Identifier chosen by the client. If it exists already, the answer is 409.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
    /// Position for sorting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<i64>,
    /// Camera without perspective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orthogonal_camera: Option<OrthogonalCamera>,
    /// Camera with perspective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perspective_camera: Option<PerspectiveCamera>,
    /// Lines.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub lines: Option<Vec<Line>>,
    /// Section planes.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub clipping_planes: Option<Vec<ClippingPlane>>,
    /// Pictures inside the model.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub bitmaps: Option<Vec<BitmapCreate>>,
    /// Picture of the view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<SnapshotCreate>,
    /// Selected, colored and visible elements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Components>,
}

impl Validate for ViewpointCreate {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        self.check_parts(&mut check);
        if let Some(camera) = &self.orthogonal_camera {
            let path = "orthogonal_camera";
            check_direction(
                &mut check,
                camera.camera_direction,
                path,
                "camera_direction",
            );
            check_direction(
                &mut check,
                camera.camera_up_vector,
                path,
                "camera_up_vector",
            );
            check_positive(
                &mut check,
                camera.view_to_world_scale,
                path,
                "view_to_world_scale",
            );
            check_positive(&mut check, camera.aspect_ratio, path, "aspect_ratio");
        }
        if let Some(camera) = &self.perspective_camera {
            let path = "perspective_camera";
            check_direction(
                &mut check,
                camera.camera_direction,
                path,
                "camera_direction",
            );
            check_direction(
                &mut check,
                camera.camera_up_vector,
                path,
                "camera_up_vector",
            );
            check_positive(&mut check, camera.aspect_ratio, path, "aspect_ratio");
            check.that(
                camera.field_of_view > 0.0 && camera.field_of_view < 180.0,
                "perspective_camera.field_of_view",
                "must be between 0 and 180 degrees",
            );
        }
        for (index, plane) in self.clipping_planes.iter().flatten().enumerate() {
            let path = format!("clipping_planes[{index}]");
            check_direction(&mut check, plane.direction, &path, "direction");
        }
        for (index, bitmap) in self.bitmaps.iter().flatten().enumerate() {
            let path = format!("bitmaps[{index}]");
            check_direction(&mut check, bitmap.normal, &path, "normal");
            check_direction(&mut check, bitmap.up, &path, "up");
            check_positive(&mut check, bitmap.height, &path, "height");
            check_image(
                &mut check,
                bitmap.bitmap_type,
                &bitmap.bitmap_data,
                &path,
                "bitmap_data",
            );
        }
        if let Some(picture) = &self.snapshot {
            let (kind, data) = (picture.snapshot_type, &picture.snapshot_data);
            check_image(&mut check, kind, data, "snapshot", "snapshot_data");
        }
        if let Some(components) = &self.components {
            check_components(&mut check, components);
        }
        check.finish()
    }
}

impl ViewpointCreate {
    /// The four rules about which parts a viewpoint needs.
    fn check_parts(&self, check: &mut Check) {
        let has_camera = self.orthogonal_camera.is_some() || self.perspective_camera.is_some();
        let has_details = self.lines.iter().flatten().next().is_some()
            || self.clipping_planes.iter().flatten().next().is_some()
            || self.bitmaps.iter().flatten().next().is_some()
            || self.components.is_some();
        check.that(
            self.orthogonal_camera.is_none() || self.perspective_camera.is_none(),
            "perspective_camera",
            "only one camera is allowed",
        );
        check.that(
            has_camera || self.snapshot.is_some(),
            "snapshot",
            "a camera or a snapshot is required",
        );
        check.that(
            has_camera || !has_details,
            "perspective_camera",
            "lines, clipping planes, bitmaps and components require a camera",
        );
    }
}

fn check_direction(check: &mut Check, value: Direction, path: &str, name: &str) {
    check.that(
        value.x != 0.0 || value.y != 0.0 || value.z != 0.0,
        format!("{path}.{name}"),
        "must not be zero",
    );
}

fn check_positive(check: &mut Check, value: f64, path: &str, name: &str) {
    check.that(value > 0.0, format!("{path}.{name}"), "must be positive");
}

fn check_image(check: &mut Check, kind: ImageType, data: &Base64, path: &str, name: &str) {
    check.that(
        kind.matches(&data.0),
        format!("{path}.{name}"),
        "is not a picture of the stated format",
    );
}

fn check_components(check: &mut Check, components: &Components) {
    check.that(
        components.visibility.is_some(),
        "components.visibility",
        "is required",
    );
    let identify = |check: &mut Check, list: Option<&Vec<Component>>, path: &str| {
        for (index, component) in list.into_iter().flatten().enumerate() {
            check.that(
                component.ifc_guid.is_some() || component.authoring_tool_id.is_some(),
                format!("{path}[{index}]"),
                "ifc_guid or authoring_tool_id is required",
            );
        }
    };
    identify(check, components.selection.as_ref(), "components.selection");
    let visibility = components.visibility.as_ref();
    let exceptions = visibility.and_then(|visibility| visibility.exceptions.as_ref());
    identify(check, exceptions, "components.visibility.exceptions");
    for (index, coloring) in components.coloring.iter().flatten().enumerate() {
        let path = format!("components.coloring[{index}]");
        let color = &coloring.color;
        check.that(
            matches!(color.len(), 6 | 8) && color.bytes().all(|byte| byte.is_ascii_hexdigit()),
            format!("{path}.color"),
            "must have 6 or 8 hexadecimal digits",
        );
        identify(
            check,
            Some(&coloring.components),
            &format!("{path}.components"),
        );
    }
}

/// Selected elements of a viewpoint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    /// The elements.
    #[serde(default, deserialize_with = "crate::serde_helpers::list")]
    pub selection: Vec<Component>,
}

/// Colored elements of a viewpoint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColoringList {
    /// The elements by color.
    #[serde(default, deserialize_with = "crate::serde_helpers::list")]
    pub coloring: Vec<Coloring>,
}

/// Visible elements of a viewpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibilityInfo {
    /// The rule and its exceptions.
    pub visibility: Visibility,
}
