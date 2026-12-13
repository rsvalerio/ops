//! Extension framework macros: `impl_extension`!, `data_field`!, `test_datasource_extension`!.

/// Implements `Extension` from constants plus registration blocks.
///
/// Optional `stack:` and `command_names:` arms; the `factory:` arm also registers
/// the extension in `EXTENSION_REGISTRY`.
#[macro_export]
macro_rules! impl_extension {
    (@accessors $name:expr, $desc:expr, $short:expr, $types:expr, $dp:expr $(, stack: $stack:expr)? $(, command_names: $cn:expr)?) => {
        fn name(&self) -> &'static str {
            $name
        }
        fn description(&self) -> &'static str {
            $desc
        }
        fn shortname(&self) -> &'static str {
            $short
        }
        fn types(&self) -> $crate::ExtensionType {
            $types
        }
        $(
            fn stack(&self) -> Option<$crate::Stack> {
                $stack
            }
        )?
        $(
            fn command_names(&self) -> &'static [&'static str] {
                $cn
            }
        )?
        fn data_provider_name(&self) -> Option<&'static str> {
            $dp
        }
    };

    // Internal rule: the auto-registration static shared by both factory arms.
    // linkme emits `#[link_section]` (unsafe) on the static, and rustc ignores an `#[allow]` on
    // the invocation, so it sits here; invoking crates must not `forbid(unsafe_code)` (E0451).
    (@factory $factory_ident:ident = $factory_fn:expr) => {
        #[allow(unsafe_code)]
        #[$crate::__private::linkme::distributed_slice($crate::EXTENSION_REGISTRY)]
        #[linkme(crate = $crate::__private::linkme)]
        static $factory_ident: $crate::ExtensionFactory = $factory_fn;
    };

    // Full form with register_commands + factory (auto-registration)
    (
        $struct:ty,
        name: $name:expr,
        description: $desc:expr,
        shortname: $short:expr,
        types: $types:expr,
        $(stack: $stack:expr,)?
        $(command_names: $cn:expr,)?
        data_provider_name: $dp:expr,
        register_commands: |$self_cmd:ident, $reg_cmd:ident| $cmd_body:block,
        register_data_providers: |$self_dp:ident, $reg_dp:ident| $dp_body:block,
        factory: $factory_ident:ident = $factory_fn:expr $(,)?
    ) => {
        $crate::impl_extension! {
            $struct,
            name: $name,
            description: $desc,
            shortname: $short,
            types: $types,
            $(stack: $stack,)?
            $(command_names: $cn,)?
            data_provider_name: $dp,
            register_commands: |$self_cmd, $reg_cmd| $cmd_body,
            register_data_providers: |$self_dp, $reg_dp| $dp_body,
        }
        $crate::impl_extension!(@factory $factory_ident = $factory_fn);
    };

    // Full form with register_commands, no factory
    (
        $struct:ty,
        name: $name:expr,
        description: $desc:expr,
        shortname: $short:expr,
        types: $types:expr,
        $(stack: $stack:expr,)?
        $(command_names: $cn:expr,)?
        data_provider_name: $dp:expr,
        register_commands: |$self_cmd:ident, $reg_cmd:ident| $cmd_body:block,
        register_data_providers: |$self_dp:ident, $reg_dp:ident| $dp_body:block $(,)?
    ) => {
        impl $crate::Extension for $struct {
            $crate::impl_extension!(@accessors $name, $desc, $short, $types, $dp $(, stack: $stack)? $(, command_names: $cn)?);
            fn register_commands(&self, registry: &mut $crate::CommandRegistry) {
                let $self_cmd = self;
                let $reg_cmd = registry;
                $cmd_body
            }
            fn register_data_providers(&self, registry: &mut $crate::DataRegistry) {
                let $self_dp = self;
                let $reg_dp = registry;
                $dp_body
            }
        }
    };

    // Short form with factory (auto-registration, no register_commands)
    (
        $struct:ty,
        name: $name:expr,
        description: $desc:expr,
        shortname: $short:expr,
        types: $types:expr,
        $(stack: $stack:expr,)?
        $(command_names: $cn:expr,)?
        data_provider_name: $dp:expr,
        register_data_providers: |$self_dp:ident, $reg_dp:ident| $dp_body:block,
        factory: $factory_ident:ident = $factory_fn:expr $(,)?
    ) => {
        $crate::impl_extension! {
            $struct,
            name: $name,
            description: $desc,
            shortname: $short,
            types: $types,
            $(stack: $stack,)?
            $(command_names: $cn,)?
            data_provider_name: $dp,
            register_data_providers: |$self_dp, $reg_dp| $dp_body,
        }
        $crate::impl_extension!(@factory $factory_ident = $factory_fn);
    };

    // Short form without register_commands, no factory
    (
        $struct:ty,
        name: $name:expr,
        description: $desc:expr,
        shortname: $short:expr,
        types: $types:expr,
        $(stack: $stack:expr,)?
        $(command_names: $cn:expr,)?
        data_provider_name: $dp:expr,
        register_data_providers: |$self_dp:ident, $reg_dp:ident| $dp_body:block $(,)?
    ) => {
        impl $crate::Extension for $struct {
            $crate::impl_extension!(@accessors $name, $desc, $short, $types, $dp $(, stack: $stack)? $(, command_names: $cn)?);
            fn register_commands(&self, _registry: &mut $crate::CommandRegistry) {}
            fn register_data_providers(&self, registry: &mut $crate::DataRegistry) {
                let $self_dp = self;
                let $reg_dp = registry;
                $dp_body
            }
        }
    };
}

/// Shorthand macro for constructing a [`crate::data::DataField`].
///
/// # Example
///
/// ```ignore
/// use ops_extension::data_field;
///
/// let fields = vec![
///     data_field!("name", "str", "Package name"),
///     data_field!("version", "str", "Package version string"),
/// ];
/// ```
#[macro_export]
macro_rules! data_field {
    ($name:expr, $type_name:expr, $description:expr) => {
        $crate::DataField::new($name, $type_name, $description)
    };
}

/// Macro to generate standard extension registration tests for datasource extensions.
/// # Example
///
/// ```ignore
/// ops_extension::test_datasource_extension!(
///     MetadataExtension,
///     name: "metadata",
///     data_provider: "metadata"
/// );
/// ```
#[macro_export]
macro_rules! test_datasource_extension {
    ($ext:expr, name: $name:expr, data_provider: $dp:expr) => {
        #[test]
        fn extension_name() {
            assert_eq!($crate::Extension::name(&$ext), $name);
        }

        #[test]
        fn extension_registers_data_provider() {
            let mut registry = $crate::DataRegistry::new();
            $crate::Extension::register_data_providers(&$ext, &mut registry);
            assert!(registry.get($dp).is_some());
        }
    };
}
