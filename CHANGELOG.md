# Changelog
All notable changes to this project will be documented in this file. See [conventional commits](https://www.conventionalcommits.org/) for commit guidelines.

- - -
## [v0.114.1](https://github.com/rsvalerio/ops/compare/f649d74524f815f50192e3058f899904dff3e8ff..v0.114.1) - 2026-12-31
#### 🐛 Bug Fixes
- (**cli**) check the exact .ops.toml a scaffold would write - ([6928275](https://github.com/rsvalerio/ops/commit/69282756c6f27a026c46f55bf8c7523e1659f8dc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) match the .deb spec check to the binaries cargo builds - ([38b0588](https://github.com/rsvalerio/ops/commit/38b05883072a7875af6622a6cb03c692d9557b88)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) match the .deb spec check to the binaries cargo builds - ([e451482](https://github.com/rsvalerio/ops/commit/e451482c3b0110016b797d0b4ad38b881c5dd533)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- stop a release by hand at the first failed step - ([5153a5d](https://github.com/rsvalerio/ops/commit/5153a5deec2ee9cc6612bb16af3e6568b7e00dfe)) - [@rsvalerio](https://github.com/rsvalerio)
- sign, push and dispatch a release made by hand - ([39358e8](https://github.com/rsvalerio/ops/commit/39358e86845114f2dcaa0a9e6ff3e32eb6b7e287)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- release with ops bump instead of cocogitto - ([f649d74](https://github.com/rsvalerio/ops/commit/f649d74524f815f50192e3058f899904dff3e8ff)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.114.0](https://github.com/rsvalerio/ops/compare/9a4a25861a9be5055a821e14e60f43c9019b9593..v0.114.0) - 2026-12-31
#### 🚀 Features
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**cli**) scaffold ops bump and make the container opt-in - ([9a4a258](https://github.com/rsvalerio/ops/commit/9a4a25861a9be5055a821e14e60f43c9019b9593)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) read the foundation's files capped and put ci.yml back - ([5ddb413](https://github.com/rsvalerio/ops/commit/5ddb41341026cf014ae58178aba1f79413f889f7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) read every foundation file inside the repo only - ([733b171](https://github.com/rsvalerio/ops/commit/733b171743c6890e9d42ffaf22eade73160c105e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) keep the release checks from reading config outside the repo - ([3ac2c9a](https://github.com/rsvalerio/ops/commit/3ac2c9afdfe99c810dfdf95f8e8477aae20afd0c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) refuse a ci.yml outside the repo in the service scaffold - ([3cd8234](https://github.com/rsvalerio/ops/commit/3cd8234136854e09cdb29da505f7b36923f2b5f0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) refuse a service scaffold before it replaces ci.yml - ([5587f47](https://github.com/rsvalerio/ops/commit/5587f47b9975d956d2715308bb72042bdbcb0ea9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) refuse a service scaffold before it replaces ci.yml - ([196a360](https://github.com/rsvalerio/ops/commit/196a360c2993f63958b67660805a0a2a735c4b76)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) keep the image and build the right binary in ops init - ([06c6b3a](https://github.com/rsvalerio/ops/commit/06c6b3a8eca18d8fbd1d62117d2a1ff96d7193a4)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.113.0](https://github.com/rsvalerio/ops/compare/a9c745c70b0044542d66b436dd80a2ba66ec5deb..v0.113.0) - 2026-12-31
#### 🚀 Features
- (**config**) lint and test feature sets alone with [cargo.feature_sets] - ([516f445](https://github.com/rsvalerio/ops/commit/516f44501004241389b8671bf4f0489ecdd61987)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**config**) let clones reach the feature set commands - ([e3e9909](https://github.com/rsvalerio/ops/commit/e3e990925e02f3928e1c177faba0105b51688d6a)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- pin ops 0.112.0 and leave more of .ops.toml to its defaults - ([858fedb](https://github.com/rsvalerio/ops/commit/858fedb3379880a3df3955954d76e21f274fb6b5)) - [@rsvalerio](https://github.com/rsvalerio)
- pin ops 0.111.0 and drop the gates it runs by default - ([a9c745c](https://github.com/rsvalerio/ops/commit/a9c745c70b0044542d66b436dd80a2ba66ec5deb)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.112.0](https://github.com/rsvalerio/ops/compare/28482e075000741300e0d881fd175ad7317bc4d7..v0.112.0) - 2026-12-31
#### 🚀 Features
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**cli**) add ops secrets, a commit-msg hook and the gate composite - ([28482e0](https://github.com/rsvalerio/ops/commit/28482e075000741300e0d881fd175ad7317bc4d7)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) fail ops secrets where git cannot list the history - ([bed9c38](https://github.com/rsvalerio/ops/commit/bed9c382c402cca02777c52ed38171603f6ca4e6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) scan what a merge commit adds for secrets - ([c87012e](https://github.com/rsvalerio/ops/commit/c87012eb2ae57235d283c71a1cec547f35271baa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) check both hooks before installing either - ([d02c31a](https://github.com/rsvalerio/ops/commit/d02c31aac8ce5b1358c96107ed15293f47db3aaa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) install hooks only where git reads them - ([2a53c75](https://github.com/rsvalerio/ops/commit/2a53c75bea09c6083c85c4b0827fb706ae9a969e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cli**) run the ops secrets tests on a git without remerge diffs - ([cb44375](https://github.com/rsvalerio/ops/commit/cb44375147b44c6b1e0e6b9d1471b0c6a4d7c19f)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.111.0](https://github.com/rsvalerio/ops/compare/fb0c91ad680c09eccc8231f9e56a9e3652b8f596..v0.111.0) - 2026-12-31
#### 🚀 Features
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**config**) close the gaps in the new Rust defaults - ([7b53bfe](https://github.com/rsvalerio/ops/commit/7b53bfe49a97e3147cdf59a2746bd577db99d59c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) make the house gates Rust defaults and add [skip] - ([fb0c91a](https://github.com/rsvalerio/ops/commit/fb0c91ad680c09eccc8231f9e56a9e3652b8f596)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) stop scaffolding the gates that became defaults - ([3df9ec1](https://github.com/rsvalerio/ops/commit/3df9ec119eeaecfbe87254e194a2566f34f443fc)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) explain nothing when the config does not load - ([22ddb83](https://github.com/rsvalerio/ops/commit/22ddb8316d70fb5314563f9df97cb30ea59b45d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) run nothing when the config does not load - ([dc17c21](https://github.com/rsvalerio/ops/commit/dc17c216df597f941cdf2b745cabda343e7b9a2d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) ask cargo for the members ops msrv checks - ([bacf61a](https://github.com/rsvalerio/ops/commit/bacf61a93a7dc8273783beef6fabb45635bc6fa7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) repair locking in .ops.d and read members safely - ([3cbeaee](https://github.com/rsvalerio/ops/commit/3cbeaee90646d32b0dd90e6fabba911618e78880)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) file the tasks that move the house gates into ops - ([5a5e8eb](https://github.com/rsvalerio/ops/commit/5a5e8ebc4d2fcb7eacf0a9148e0a70a5cd351952)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.110.0](https://github.com/rsvalerio/ops/compare/cccb9aad30bfe3104408935b05d1ad7d24cbb54a..v0.110.0) - 2026-12-31
#### 🚀 Features
- (**cli**) release with ops bump - ([cccb9aa](https://github.com/rsvalerio/ops/commit/cccb9aad30bfe3104408935b05d1ad7d24cbb54a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) keep a directory that a failed ops bump did not make - ([93a238c](https://github.com/rsvalerio/ops/commit/93a238ccd5bc58eb06976d3d4bbe9f9822f83f88)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) refuse ops bump during a merge and undo directories too - ([20658da](https://github.com/rsvalerio/ops/commit/20658da07f62c608a0874715eff693f1f31b96e4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) make a breaking change on 0.x a minor release in ops bump - ([8aba3c4](https://github.com/rsvalerio/ops/commit/8aba3c4aa8412338385fa16228ac8ac3722172af)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.109.0](https://github.com/rsvalerio/ops/compare/25b7caba619530df5a128c2beec62876729de8a0..v0.109.0) - 2026-12-30
#### 🚀 Features
- (**cli**) add ops bump --dry-run - ([25b7cab](https://github.com/rsvalerio/ops/commit/25b7caba619530df5a128c2beec62876729de8a0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) show ops bump only in Rust projects and pass over symlinked files - ([76b6302](https://github.com/rsvalerio/ops/commit/76b6302226e6855e8f9b46a2ca2c2df60f1a0f3c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) take braces in a plain member path literally in ops bump --dry-run - ([f786357](https://github.com/rsvalerio/ops/commit/f78635799ad778543d9da46fb64aa2aa938fe93e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) skip files in the middle of a member glob in ops bump --dry-run - ([16734ce](https://github.com/rsvalerio/ops/commit/16734ce24313550aa8052242e01095e3e6131462)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) match cargo's member globs in ops bump --dry-run - ([8f21dac](https://github.com/rsvalerio/ops/commit/8f21dac54df8343f5b294a89ac2af4fa1a934521)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) close the review gaps in ops bump --dry-run - ([2ce752c](https://github.com/rsvalerio/ops/commit/2ce752c2648437394c0ca1884e759d6cf7fffec2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- record ops lint-commits as shipped and correct the 0.x breaking rule - ([4e9aa00](https://github.com/rsvalerio/ops/commit/4e9aa0026ab29bffdbb8e6314fa02b025aa304ce)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.108.0](https://github.com/rsvalerio/ops/compare/f1a2a04781e278a447d282cabbbf54cf05b9318d..v0.108.0) - 2026-12-30
#### 🚀 Features
- (**cli**) let amend! commits through the commit-msg check - ([40066cc](https://github.com/rsvalerio/ops/commit/40066cc87667aa1ab6caf63405baa54471e4297f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) let fixup! and squash! commits through the commit-msg check - ([811816f](https://github.com/rsvalerio/ops/commit/811816fc666054709c19fbc149e7eb08a77ff25a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) add ops lint-commits - ([f20c973](https://github.com/rsvalerio/ops/commit/f20c9730595a2e5b8f2faeed29dd0155f594380a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) read an amend! replacement message as git does - ([39dce2d](https://github.com/rsvalerio/ops/commit/39dce2d5cfd0ee64162723348a42f70516536690)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) check an amend! commit by its replacement message - ([d8f0274](https://github.com/rsvalerio/ops/commit/d8f02749a3fa81f2bb8c75b45cd1e94df67a6560)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) do not refuse a valid message under core.commentChar=auto - ([82caba5](https://github.com/rsvalerio/ops/commit/82caba51cd46edf527acbcaab3ad0a6b0e8ed165)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) tighten lint-commits on scope colons and message cleanup - ([8f49c2b](https://github.com/rsvalerio/ops/commit/8f49c2b792aa8f78a832c7c2ee71f2de58e312ed)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) close the review gaps in ops lint-commits - ([4350c25](https://github.com/rsvalerio/ops/commit/4350c25dd3855fef74ab6287dfce41c0c4be1612)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**plans**) choose the bump engine by cog.toml and fix the lint ranges - ([10f1573](https://github.com/rsvalerio/ops/commit/10f15738277c39eda74213e7124d234dd50481e6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) close the review gaps in the ops bump plan - ([46bffaf](https://github.com/rsvalerio/ops/commit/46bffaf23673acced10f8fdd25189c43e3fbfdda)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) move the ops bump plan to .ops.toml and add commit linting - ([6bcdb51](https://github.com/rsvalerio/ops/commit/6bcdb51d7e34e528a017486737d0a44fbc98c222)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**lock**) wait for the lock notice instead of a fixed delay - ([f1a2a04](https://github.com/rsvalerio/ops/commit/f1a2a04781e278a447d282cabbbf54cf05b9318d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**deps**) combine dependabot updates - ([62cf08f](https://github.com/rsvalerio/ops/commit/62cf08f48d036ab9c2ef0a769101816243bcb868)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.107.0](https://github.com/rsvalerio/ops/compare/9a0d18407f9ac8d892e4f24d6a93011dbd8ed5b2..v0.107.0) - 2026-12-30
#### 🚀 Features
- (**backlog**) deprecate create-review-tasks - ([9a0d184](https://github.com/rsvalerio/ops/commit/9a0d18407f9ac8d892e4f24d6a93011dbd8ed5b2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) keep --dry-run in the create-review-tasks replacement - ([24d6996](https://github.com/rsvalerio/ops/commit/24d6996c2e76e08cded0dd00d73404fff658f998)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**backlog**) document migration to create-skill-tasks - ([901f999](https://github.com/rsvalerio/ops/commit/901f999da91a0894f97f01286caeefeda5ea6115)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.106.0](https://github.com/rsvalerio/ops/compare/c2cb399e293821c08c838dbc440cc26fce3ea7c0..v0.106.0) - 2026-12-29
#### 🚀 Features
- (**backlog**) add create-skill-tasks command - ([b768940](https://github.com/rsvalerio/ops/commit/b76894076c4d1180c89283509e1dd7730d236865)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) run any skill over each component - ([0ee79e3](https://github.com/rsvalerio/ops/commit/0ee79e329752963ca5d718a52dcd35058903e2b5)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) recognize renamed requests and unmatched workspace members - ([e7a50e2](https://github.com/rsvalerio/ops/commit/e7a50e27b2d97f5148925e99d12b5566b2357391)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) keep create-skill-tasks from targeting the wrong tasks or folders - ([8ee0ffa](https://github.com/rsvalerio/ops/commit/8ee0ffa83af369038e0031598cd5c81235015771)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**backlog**) document create-skill-tasks and --delete - ([d079b01](https://github.com/rsvalerio/ops/commit/d079b01ead0a9a6f5695fca7a3bde02ea1b5267b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) add create-skill-tasks plan - ([4a32fc4](https://github.com/rsvalerio/ops/commit/4a32fc427e9a6e2c69e80cea51e4602cd2dbf9b4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) check requirements up front and record trees in ops bump fixtures - ([9a1d254](https://github.com/rsvalerio/ops/commit/9a1d2549c102c2f0f0d3d1ef21c46a1cb957be48)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) list every ops bump refusal as a deliberate difference - ([7e9badb](https://github.com/rsvalerio/ops/commit/7e9badbd716075e95a6c764b68a4f7086d5232b6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) refuse symlinks at any path component in ops bump - ([fee1ac5](https://github.com/rsvalerio/ops/commit/fee1ac5bc3467edfd130ee47ff29153436105ea0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) tighten the ops bump version and path checks - ([404cf8e](https://github.com/rsvalerio/ops/commit/404cf8ebb1f71df2583b7220449ea2eefa088da7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) add --version and close the review gaps in ops bump - ([c9baa74](https://github.com/rsvalerio/ops/commit/c9baa7478958bb447835907374205d5c555ed203)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) end the ops bump plan with one newline - ([29e57eb](https://github.com/rsvalerio/ops/commit/29e57eb04c7da475717bec8515e6be6e16a89dde)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) set the version natively in ops bump - ([2637c4f](https://github.com/rsvalerio/ops/commit/2637c4f861cb51c6dbf4e770c13fa43930077797)) - [@rsvalerio](https://github.com/rsvalerio)
- (**plans**) add the ops bump plan to replace cocogitto - ([b40f617](https://github.com/rsvalerio/ops/commit/b40f617c37ca64d45fd1268c558230fe7b7f1ea6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**create-review-tasks**) depend on ops-about for project units - ([0f6c360](https://github.com/rsvalerio/ops/commit/0f6c360a7e4e52ea63bce45da60664ca2788efaa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) batch dependabot updates - ([c3bb181](https://github.com/rsvalerio/ops/commit/c3bb181bdbf7044ea5ce47a21e728823fb9298f2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump tokio from 1.54.1 to 1.54.2 (#224) - ([7ed137d](https://github.com/rsvalerio/ops/commit/7ed137d1df1827ee09a2f9becce26739d5be92eb)) - dependabot[bot], dependabot[bot]
- (**deps**) bump indexmap from 2.14.2 to 2.15.0 (#223) - ([c2cb399](https://github.com/rsvalerio/ops/commit/c2cb399e293821c08c838dbc440cc26fce3ea7c0)) - dependabot[bot], dependabot[bot]

- - -

## [v0.105.0](https://github.com/rsvalerio/ops/compare/ae942b76057a6e279a3bb91d3be879e23b381c6b..v0.105.0) - 2026-12-13
#### 🚀 Features
- (**foundation**) service docker.yml runs forge's image-smoke - ([771c490](https://github.com/rsvalerio/ops/commit/771c49068c860da77ea087c3fdfae0d1e05749c2)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**mise**) pin ops 0.104.1 and drop the foundation template-pin waivers - ([ae942b7](https://github.com/rsvalerio/ops/commit/ae942b76057a6e279a3bb91d3be879e23b381c6b)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.104.1](https://github.com/rsvalerio/ops/compare/62ba496e84b83de3aa9f826fa1035baef19e7c3b..v0.104.1) - 2026-12-13
#### 🐛 Bug Fixes
- (**foundation**) release the rust 1.100.1, cargo-deny 0.22.3, trivy 0.77.0 and cargo-llvm-cov 0.9.4 template pins - ([f85c408](https://github.com/rsvalerio/ops/commit/f85c4086058997df60a6271f8b74cee6797c98b6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**about,cargo-toml**) cut comments in rust about and cargo-toml extensions - ([dd8d3b7](https://github.com/rsvalerio/ops/commit/dd8d3b774ad6eb8e9d816c4b74cb514960f34831)) - [@rsvalerio](https://github.com/rsvalerio)
- (**contributing**) add a comment policy - ([af5fae3](https://github.com/rsvalerio/ops/commit/af5fae300f72bb7a05730837c3765a7bb444c60c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) drop the private intra-doc link on AboutCard::builder - ([2cf7414](https://github.com/rsvalerio/ops/commit/2cf74147c90d6d0215f9d3e71618b69ccca6d35a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) cut comments in expand, output, paths, stack and the rest - ([fc7b225](https://github.com/rsvalerio/ops/commit/fc7b225eba93d66e3e351ba0f9301dd26378f691)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) cut comments in bounded_read and config - ([67f2c91](https://github.com/rsvalerio/ops/commit/67f2c91e1fd3ead805d31573330369c397bda577)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) cut comments to what the code cannot say - ([02df425](https://github.com/rsvalerio/ops/commit/02df4258b5940ec77f4db9b55259efad62b76cb1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-extensions**) cut comments in loc, metadata and test-coverage - ([3341b4a](https://github.com/rsvalerio/ops/commit/3341b4ade3d178e1fc36b1588c8c0e2b4c1ca9c4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-extensions**) cut comments in cargo-update, create-review-tasks, deps and foundation - ([1481969](https://github.com/rsvalerio/ops/commit/14819699d1f9a17c1ca578f3dbaf95c48ca727da)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**cargo**) cut manifest comments to the non-obvious why - ([d618461](https://github.com/rsvalerio/ops/commit/d618461565ceadfce7e7133d797bd2dccdf404d9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) batch dependabot updates - ([830c9e8](https://github.com/rsvalerio/ops/commit/830c9e8c03df42dcd08a4166dc0ff075a70b078d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- cut comments to the non-obvious why - ([6ee2b83](https://github.com/rsvalerio/ops/commit/6ee2b8359c52eef7e02fa76cf4e6f64c236959c9)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) cut comments in cli commands (run…workspace) and tests - ([1284158](https://github.com/rsvalerio/ops/commit/12841581757c0d64fb63c542d58ce9a025f7f249)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) cut comments in cli commands (about…row) - ([3fa3bea](https://github.com/rsvalerio/ops/commit/3fa3bea98af59c946cac45e816e108277ae03ec1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) cut comments in go, java, node and python extensions - ([b9a6a4d](https://github.com/rsvalerio/ops/commit/b9a6a4d909e1aa3dd722df5f8523f438ea9cbb11)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform**) cut comments in terraform extensions - ([839d238](https://github.com/rsvalerio/ops/commit/839d23892195c2c1ef4da9542cfb024c86dba546)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) cut comments to what the code cannot say - ([da9287f](https://github.com/rsvalerio/ops/commit/da9287f53bd8fb75d2ba8f387002b3f092620a6e)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 55 - ([f03998b](https://github.com/rsvalerio/ops/commit/f03998b992d13649dbaed7a902b2d894fe1fe04f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 57 - ([c4db59b](https://github.com/rsvalerio/ops/commit/c4db59bcfec4afb6325f09edcfec2741aca2d932)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 56 - ([4ac57b4](https://github.com/rsvalerio/ops/commit/4ac57b401b4360a30632f248ced6be95afe01e41)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 54 - ([8496154](https://github.com/rsvalerio/ops/commit/849615489d1c6d159388a430040a1429e72f0fc1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 53 - ([5973b01](https://github.com/rsvalerio/ops/commit/5973b01e66b8814dbd1c6429f6adce2c7f4296f2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 52 - ([c2e3bfb](https://github.com/rsvalerio/ops/commit/c2e3bfbf110c27814d419c9963ec08fcdea316ae)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 49 - ([95658ff](https://github.com/rsvalerio/ops/commit/95658ff003ddedec7f9e200a79fd7967f59ef973)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 48 - ([c3c5d44](https://github.com/rsvalerio/ops/commit/c3c5d448e3a7e4977cd9aa525ff3fb1f9c3eb1db)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 50 - ([197a79b](https://github.com/rsvalerio/ops/commit/197a79b488bf82f4adaf7f7397a5c9822d1bf12a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 51 - ([543f648](https://github.com/rsvalerio/ops/commit/543f648b3fe5a4882a66a7ed4edf182b7d191e1f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) cut comments in the backlog crate to what the code cannot say - ([1cd42b2](https://github.com/rsvalerio/ops/commit/1cd42b2c4492ab9a336067382a476b88b5c05f54)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file and triage comment-cleanup tasks - ([d43ab55](https://github.com/rsvalerio/ops/commit/d43ab55f29ff82c6b7d37e12cb1163786a44704c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) cut config and script comments to the non-obvious why - ([15c55a6](https://github.com/rsvalerio/ops/commit/15c55a69fd292f3eeac51b84447a687c71a4756f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) trim default .ops.toml comments - ([f8b6123](https://github.com/rsvalerio/ops/commit/f8b6123cba802a32b29dd0a2269c282f0a52ba0a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) cut comments in the extension crate to what the code cannot say - ([af4bb53](https://github.com/rsvalerio/ops/commit/af4bb53a390af608f7c455a81f86fd0e96926a3f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) cut comments in about, checkers, coderabbit, sqlite, text-fixers and tokei to what the code cannot say - ([437e21a](https://github.com/rsvalerio/ops/commit/437e21a68e05e1f7144bda15fd56ac3b2c73a2c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) cut comments in create-review-tasks, git, hook-common and run-before hooks - ([1d28494](https://github.com/rsvalerio/ops/commit/1d28494400c867eb455c2de7739293c81be0e09a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) trim template comments to what users need - ([465d36b](https://github.com/rsvalerio/ops/commit/465d36bdbb3a3d1913c5fad6c321fd2d7b557f5c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) pin rust 1.100.1, cargo-deny 0.22.3, trivy 0.77.0 and cargo-llvm-cov 0.9.4 - ([62ba496](https://github.com/rsvalerio/ops/commit/62ba496e84b83de3aa9f826fa1035baef19e7c3b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**mise**) move ops's own pins with the template, waived until the next release - ([c021d4b](https://github.com/rsvalerio/ops/commit/c021d4bf3a9b1c612c4a057fb277ce12aca84866)) - [@rsvalerio](https://github.com/rsvalerio)
- (**mise**) keep ops's own pins until a release carries the new template - ([5ac5d15](https://github.com/rsvalerio/ops/commit/5ac5d154ec4d98e471571dfa3d071c95cdafe392)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.104.0](https://github.com/rsvalerio/ops/compare/a3c2d36ca1f0196f914ae5a853c5c326e647d53c..v0.104.0) - 2026-12-13
#### 🚀 Features
- (**foundation**) let the service image take dist's prebuilt binary - ([b262cf3](https://github.com/rsvalerio/ops/commit/b262cf39a4a79291dc3d18182488dc7c41f97fbf)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add TASK-2931, closed as Done - ([bb03e94](https://github.com/rsvalerio/ops/commit/bb03e9468be1129eb832aa3baafc1aacea77f310)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2923 after v0.103.0 released green - ([3dd5fa6](https://github.com/rsvalerio/ops/commit/3dd5fa662cca5289f1fd3b5aa3c8eb42abb56d0a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2917 and TASK-2920 after end-to-end scaffold check - ([e7411c8](https://github.com/rsvalerio/ops/commit/e7411c8733f2fcb36e1feb1bcc3ebb6939e77784)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2914 as obsolete - ([a3c2d36](https://github.com/rsvalerio/ops/commit/a3c2d36ca1f0196f914ae5a853c5c326e647d53c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) move serde off the yanked 1.0.229 - ([2694d1a](https://github.com/rsvalerio/ops/commit/2694d1a6ea0ead6ba23ca604cbff3f9c95884f53)) - [@rsvalerio](https://github.com/rsvalerio)
- (**mise**) pin ops to 0.103.0 - ([9b11456](https://github.com/rsvalerio/ops/commit/9b11456a12cca6241f7b92bd6a4a540089f36ca1)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.103.0](https://github.com/rsvalerio/ops/compare/a82d78b94003b65e867bdc52f3c4ce6ff956408b..v0.103.0) - 2026-12-08
#### 🚀 Features
- (**foundation**) scope foundation-release to --service and pin ops and cargo-dist in mise.toml - ([e733e0b](https://github.com/rsvalerio/ops/commit/e733e0b12bb29a5c54c2c8b165c354e1902d3848)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**foundation**) widen the release gate's help with its args under --service - ([3737065](https://github.com/rsvalerio/ops/commit/373706511e8b24aa810b3490813192aa9ceed51b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) expect missing_const_for_fn on the release-only ReentryGuard stub - ([2b8dbaa](https://github.com/rsvalerio/ops/commit/2b8dbaa4b6483d6d2ca4c7a564d468b851fe3faf)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- clear private intra-doc links and drop the doc override - ([221778f](https://github.com/rsvalerio/ops/commit/221778f2d677b61fd48e5a6a0f764bd1f019e287)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**release**) make release.yml plain dist generate output - ([d4c7e3d](https://github.com/rsvalerio/ops/commit/d4c7e3d7c9b0c6612c68c4d3bd386f625319fe08)) - [@rsvalerio](https://github.com/rsvalerio)
- adopt the house gates in ops's own qa and install cargo-dist through mise - ([854943c](https://github.com/rsvalerio/ops/commit/854943c51679111b9eab9d28828fc6051ae6c136)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 47 - ([e56ac20](https://github.com/rsvalerio/ops/commit/e56ac206ad90ad5f5a34f4fb7139c65c8c87da99)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage TASK-2925..2929 into wave47 (TASK-2930) - ([973d809](https://github.com/rsvalerio/ops/commit/973d809ab33e6ebc44ea94190bbfb49d2a078d54)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file TASK-2929 and record the valycheck PR on TASK-2923 - ([60c7962](https://github.com/rsvalerio/ops/commit/60c796293bc738c42ffa1ed67a48e1d8c650abd1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file TASK-2927 and TASK-2928 - ([ac8cebf](https://github.com/rsvalerio/ops/commit/ac8cebf75586ab373c25072810e9fd6391e49315)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) mark TASK-2924 done - ([38a6370](https://github.com/rsvalerio/ops/commit/38a63706d4dfb3b0718448b51026ff76f9386b3b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file TASK-2925 and TASK-2926 - ([0d87f74](https://github.com/rsvalerio/ops/commit/0d87f74a7453a02c27581ed60b62cd9bd7f3daee)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file the release.yml migration and private doc-link follow-ups - ([a82d78b](https://github.com/rsvalerio/ops/commit/a82d78b94003b65e867bdc52f3c4ce6ff956408b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bundle dependabot bumps (#199-#203) - ([f75d915](https://github.com/rsvalerio/ops/commit/f75d91542ed222f8018c2c9e96ec607b5df75ca3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**mise**) pin ops to 0.102.0 - ([94161c6](https://github.com/rsvalerio/ops/commit/94161c69eb7243fd71f3210d15c7e05b9cf0b50d)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.102.1](https://github.com/rsvalerio/ops/compare/1fb15a249050c9d80a703fea97715cc18396e795..v0.102.1) - 2026-12-08
#### 🐛 Bug Fixes
- (**deps**) update serde_json to 1.0.157 for RUSTSEC-2026-0649, 0650 and 0659 - ([1fb15a2](https://github.com/rsvalerio/ops/commit/1fb15a249050c9d80a703fea97715cc18396e795)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.102.0](https://github.com/rsvalerio/ops/compare/d7d91daaed69ac695cc6f22c2bdb65ae574a9b35..v0.102.0) - 2026-12-06
#### 🚀 Features
- (**foundation**) scaffold dist config so release.yml is plain dist output - ([b50b57f](https://github.com/rsvalerio/ops/commit/b50b57ffaf5a59dd551d14bab5711bdee4657ab1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**lint-actions**) accept $/ self-repository refs and secrets: inherit on them - ([d7d91da](https://github.com/rsvalerio/ops/commit/d7d91daaed69ac695cc6f22c2bdb65ae574a9b35)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**foundation**) the service release jobs come from dist generate - ([36f2de7](https://github.com/rsvalerio/ops/commit/36f2de77ec32e9fcde2cfe9f22cb2538fa904099)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) record TASK-2920 --service check after the #194 rebase - ([4181304](https://github.com/rsvalerio/ops/commit/4181304649f5002774def98fee5266ccd81ba9cf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) link TASK-2920 upstream cargo-dist PR and #2282 comment - ([20f45ae](https://github.com/rsvalerio/ops/commit/20f45ae254aa6c76b762c296832d31ea84fa70e5)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.101.0](https://github.com/rsvalerio/ops/compare/a21bd53f987d20847ca137798b5ddee87ca1546d..v0.101.0) - 2026-12-06
#### 🚀 Features
- (**foundation**) scaffold and check the house gates in .ops.toml and the .gitignore baseline - ([96b4652](https://github.com/rsvalerio/ops/commit/96b46529aace05aa6809431f5b97476ba82c2c7b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) allow the pedantic and nursery lints the house does not hold code to - ([e93c458](https://github.com/rsvalerio/ops/commit/e93c45812a718c984cfee44d1ebf012ceac74bb3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust**) build public and private docs under -D warnings and run doc-ids in verify - ([531ad3c](https://github.com/rsvalerio/ops/commit/531ad3c51212cbd24217f191a576ead920538c45)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sec**) leave workspace members out of the vulnerability scan - ([cf8a3f3](https://github.com/rsvalerio/ops/commit/cf8a3f3b8d4f40c390691d226a5b4f1ffa9db2a1)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**backlog**) propose defaults vs scaffold for valycheck's house gates (TASK-2918) - ([a21bd53](https://github.com/rsvalerio/ops/commit/a21bd53f987d20847ca137798b5ddee87ca1546d)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2918 - ([70e7607](https://github.com/rsvalerio/ops/commit/70e7607177449951e72e3120451284d989f2150d)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.100.0](https://github.com/rsvalerio/ops/compare/1a078425567ccaddaf5a67ffadfd7666e68074bb..v0.100.0) - 2026-12-06
#### 🚀 Features
- (**foundation**) ops init --rust --service writes the container image and the service .deb - ([1a07842](https://github.com/rsvalerio/ops/commit/1a078425567ccaddaf5a67ffadfd7666e68074bb)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**foundation**) scaffold the service on top of the ci.yml ops init --rust writes - ([22c15ac](https://github.com/rsvalerio/ops/commit/22c15ac37c3db3604d4a5ff228fc45e6c17efb3d)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) TASK-2921 done, TASK-2922 in progress - ([421f25a](https://github.com/rsvalerio/ops/commit/421f25a752cc484490b191024682e7dc6af42cae)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.99.0](https://github.com/rsvalerio/ops/compare/5748401696e5c618c8d0622930e81ba6c90710ed..v0.99.0) - 2026-12-06
#### 🚀 Features
- (**foundation**) require ci.yml to call forge rust-ci at @v1 - ([ad277c5](https://github.com/rsvalerio/ops/commit/ad277c5347cce116a12649adf5a5bda4c6952d39)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) scaffold and check the ci.yml wrapper around forge rust-ci - ([5748401](https://github.com/rsvalerio/ops/commit/5748401696e5c618c8d0622930e81ba6c90710ed)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.98.2](https://github.com/rsvalerio/ops/compare/10fcdb4ac21e673b788bc1538a68e215a3e877cb..v0.98.2) - 2026-12-03
#### 🐛 Bug Fixes
- (**foundation**) name the .deb wrapper publish-deb-dist, as forge's release.yml calls it - ([3da2c09](https://github.com/rsvalerio/ops/commit/3da2c09deb194b7962c0d81436434987a8044905)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2916 - ([b26703d](https://github.com/rsvalerio/ops/commit/b26703d3f5a069be84e84912981e458b2f5e45f8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file the publish-deb-dist wrapper name conflict with forge - ([10fcdb4](https://github.com/rsvalerio/ops/commit/10fcdb4ac21e673b788bc1538a68e215a3e877cb)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.98.1](https://github.com/rsvalerio/ops/compare/e9fb85dbdb0ce65a3f0d607559e82b1e64d67d55..v0.98.1) - 2026-12-02
#### 🐛 Bug Fixes
- (**foundation**) keep release waivers that only the template check uses - ([aa76077](https://github.com/rsvalerio/ops/commit/aa76077c7aaaa5f23cacfa0a7aec174ca987196a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**foundation**) note release waivers under release-check - ([0b4bc8d](https://github.com/rsvalerio/ops/commit/0b4bc8db425295395c54c37c5c6a3de2f70bb5fe)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2915 - ([2cf039d](https://github.com/rsvalerio/ops/commit/2cf039deb6732529a7d881cb17bc7439c670c2a0)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlog tasks - ([e9fb85d](https://github.com/rsvalerio/ops/commit/e9fb85dbdb0ce65a3f0d607559e82b1e64d67d55)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.98.0](https://github.com/rsvalerio/ops/compare/6cf980f8b527c38eab070c76ac0cdbd293c00799..v0.98.0) - 2026-12-02
#### ⚙️ Miscellaneous
- (**deny**) drop advisory ignores tokei 15 no longer pulls in - ([dabd01c](https://github.com/rsvalerio/ops/commit/dabd01c136f3b954e08bfd0b1205fce3e0a2909a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump tokei from 14.0.0 to 15.0.0 - ([ae56ce9](https://github.com/rsvalerio/ops/commit/ae56ce99400bf43ede7837e801df4dcd826aa122)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump saphyr-parser from 0.0.6 to 0.4.1 - ([7b7ef0b](https://github.com/rsvalerio/ops/commit/7b7ef0bfd6743a04ae81d4e706f7a8e76bf75aa7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump ignore from 0.4.34 to 0.4.35 - ([04834ac](https://github.com/rsvalerio/ops/commit/04834ac3ac38efe6b49f7477d8ac5ff8ff1b66e1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump clap from 4.6.9 to 4.6.10 - ([6cf980f](https://github.com/rsvalerio/ops/commit/6cf980f8b527c38eab070c76ac0cdbd293c00799)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.97.1](https://github.com/rsvalerio/ops/compare/835642063d42b1917e4b0790ee26a93a214c7622..v0.97.1) - 2026-12-02
#### 🐛 Bug Fixes
- (**deps**) move off yanked pin-project-lite 0.2.17 - ([75d00a4](https://github.com/rsvalerio/ops/commit/75d00a41502fad04bfaf9632d9b097d95e6a77ed)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**deps**) bump anyhow from 1.0.104 to 1.0.105 - ([e797756](https://github.com/rsvalerio/ops/commit/e7977561a89e54863bd27812748f16433314230d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump jdx/mise-action from 5.3.0 to 5.4.0 - ([8356420](https://github.com/rsvalerio/ops/commit/835642063d42b1917e4b0790ee26a93a214c7622)) - dependabot[bot]

- - -

## [v0.97.0](https://github.com/rsvalerio/ops/compare/73a75e9a5eae05c62821274df2317be454f2c886..v0.97.0) - 2026-12-02
#### 🚀 Features
- (**cli**) add ops init --rust --release and ops release-check in the Rust qa - ([391c9e8](https://github.com/rsvalerio/ops/commit/391c9e8118da859d95abf8680b28cb2305cb4833)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) add the forge lint-actions allow entry in the release scaffold - ([dc5a411](https://github.com/rsvalerio/ops/commit/dc5a4114876e10c83848a2ea3a640631f0fc28ed)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) scaffold and check the release config - ([af090ea](https://github.com/rsvalerio/ops/commit/af090eadcded3468a08092772b352956dcf307c2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) union the wave parent's modified_files into wave overlap scope - ([89bc471](https://github.com/rsvalerio/ops/commit/89bc471ef6be8a9c4d8ca7f9813187849d118567)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**foundation**) recommend sccache through mise [env], not .cargo/config.toml - ([f2b768b](https://github.com/rsvalerio/ops/commit/f2b768b8e1c714dd0f05fdf51ed05b553fcb2adf)) - [@rsvalerio](https://github.com/rsvalerio)
- describe the release config scaffold and release-check - ([fdc482b](https://github.com/rsvalerio/ops/commit/fdc482b15f3274fa66c1571470e3fd9e8002125a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**lint-actions**) share the allow-prefix matcher via LintActionsSection - ([88ea03f](https://github.com/rsvalerio/ops/commit/88ea03f0805d5a05d30cff147b6fa34805d1ead6)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 45 - ([1885885](https://github.com/rsvalerio/ops/commit/18858856e084e672c44cb8bc40b1b23352779598)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file v0.96.0 release follow-up from wave 44 - ([597284b](https://github.com/rsvalerio/ops/commit/597284b67f0b1d8d1ee0aeb9fe32db3cb0c60f8c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 46 - ([e843cf2](https://github.com/rsvalerio/ops/commit/e843cf26df465fe7bca44456c25b24d920b3ff8c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 44 - ([2fa5b37](https://github.com/rsvalerio/ops/commit/2fa5b37f714ad231d8a522511aa8525ea12a4524)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage waves 44, 45 and 46 - ([bd6a2c3](https://github.com/rsvalerio/ops/commit/bd6a2c31b43285947a00528308c8d18aee082183)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) file wave overlap scope bug - ([2f896f5](https://github.com/rsvalerio/ops/commit/2f896f58fc083e9873eb2e9a040eeb3389ee2537)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 42 - ([42b01ba](https://github.com/rsvalerio/ops/commit/42b01ba1d28dbf503eb2b9981e5f0da6026031af)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 43 - ([de4db85](https://github.com/rsvalerio/ops/commit/de4db858a548afb02ff410aa68b6488081834b79)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage waves 42 and 43 - ([c60515d](https://github.com/rsvalerio/ops/commit/c60515dd30f061c06bc0401b5669fdebf50ad6ab)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cog**) restrict bumps to main with branch_whitelist - ([cba0037](https://github.com/rsvalerio/ops/commit/cba0037af2b207f09c9c1ddd8e694042d9f7b125)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cog**) clarify pre_bump_hooks comment - ([f8171e0](https://github.com/rsvalerio/ops/commit/f8171e0653c5f2ae899f36bc0a7dd1c66587182d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) restore ops pin and template licenses - ([2571a38](https://github.com/rsvalerio/ops/commit/2571a38ba771ba2035c833caeb77d4a61195e640)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlog tasks - ([155ef8d](https://github.com/rsvalerio/ops/commit/155ef8dc2fdc0a603b3b51e2fd6a5e52fd91b1a8)) - [@rsvalerio](https://github.com/rsvalerio)
- remove redundant section banners and restated comments - ([73a75e9](https://github.com/rsvalerio/ops/commit/73a75e9a5eae05c62821274df2317be454f2c886)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.96.0](https://github.com/rsvalerio/ops/compare/91ed2197f0a0d44f2efb5c4034405665691b1e84..v0.96.0) - 2026-11-25
#### 🚀 Features
- (**backlog**) add --remove-label and --set-label to task edit - ([8f4bb93](https://github.com/rsvalerio/ops/commit/8f4bb934ea7bcad44773f3f8f4fb05fbb1d84188)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**backlog**) document the task edit label flags - ([bc369e0](https://github.com/rsvalerio/ops/commit/bc369e0a4561badc080128087b587b26a47b5d07)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**deps**) bump encoding_rs_io from 0.1.7 to 0.1.8 - ([53be791](https://github.com/rsvalerio/ops/commit/53be791823e8f79ca18bd2c15a28632becc247f1)) - dependabot[bot]
- (**deps**) bump inquire from 0.9.4 to 0.9.5 - ([14598b9](https://github.com/rsvalerio/ops/commit/14598b9270a26eb238f954957d2d50690a31fd1f)) - dependabot[bot]
- (**deps**) bump serial_test from 3.5.0 to 4.0.1 - ([54d1917](https://github.com/rsvalerio/ops/commit/54d1917f1eeb2b3ecb75588d27d9662b85e90dbd)) - dependabot[bot]
- (**deps**) bump json5 from 1.3.7 to 1.3.8 - ([e0624d5](https://github.com/rsvalerio/ops/commit/e0624d506a8a6bb02fa1ae99006d17167d223329)) - dependabot[bot]
- (**deps**) bump clap from 4.6.7 to 4.6.9 - ([4dbd5a3](https://github.com/rsvalerio/ops/commit/4dbd5a37af8f54468ccc201000b2a5f3c76f7f38)) - dependabot[bot]
- (**deps**) bump actions/create-github-app-token from 3.3.0 to 3.4.0 - ([5391094](https://github.com/rsvalerio/ops/commit/539109444ed44e929571d81b3778216e346481d4)) - dependabot[bot]
- (**deps**) bump jdx/mise-action from 5.2.8 to 5.3.0 - ([661a209](https://github.com/rsvalerio/ops/commit/661a209e4eb90c7683dba9214597deb7570b2beb)) - dependabot[bot]
- raise MSRV to 1.100.0 - ([91ed219](https://github.com/rsvalerio/ops/commit/91ed2197f0a0d44f2efb5c4034405665691b1e84)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.95.0](https://github.com/rsvalerio/ops/compare/29576485c22d020e5090bd805fca9b6de375113c..v0.95.0) - 2026-11-22
#### 🚀 Features
- (**create-review-tasks**) describe how to run a review request - ([1f8549e](https://github.com/rsvalerio/ops/commit/1f8549e4ec77955f96c11536cc9b18e55616420d)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**tools**) pin ops 0.94.7 in mise.toml - ([2957648](https://github.com/rsvalerio/ops/commit/29576485c22d020e5090bd805fca9b6de375113c)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.7](https://github.com/rsvalerio/ops/compare/ba85c76e8814c41ab775ac4b976256372ee98fa9..v0.94.7) - 2026-11-22
#### 🐛 Bug Fixes
- (**deps**) parse cargo-machete 0.10 stdout progress lines - ([11860c3](https://github.com/rsvalerio/ops/commit/11860c34002eef49279ece57689494b389c207b7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**lints**) satisfy rust 1.100 clippy in production code - ([59eb217](https://github.com/rsvalerio/ops/commit/59eb217bd1c8b29b6a4be21bdc7bcda4f9527254)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cli**) drain the pty master while the locked command exits - ([7009eaf](https://github.com/rsvalerio/ops/commit/7009eaf623a6b2f4dbfcd974e77c49f8602c642e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add a canonical_tempdir fixture helper - ([3007784](https://github.com/rsvalerio/ops/commit/3007784545959c31aa102818bdfe66c53664bb66)) - [@rsvalerio](https://github.com/rsvalerio)
- (**lints**) assert with messages under the 1.100 pedantic lints - ([0b95d98](https://github.com/rsvalerio/ops/commit/0b95d98214f33886f54191b0486c7a7ce5118105)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) drain the pty while raw steps are reaped - ([ba85c76](https://github.com/rsvalerio/ops/commit/ba85c76e8814c41ab775ac4b976256372ee98fa9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) root macOS fixtures in canonical tempdirs - ([23e032b](https://github.com/rsvalerio/ops/commit/23e032bf70e2b63adb50b76ea6391721cb1c9e13)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**nextest**) kill hung tests after two minutes - ([2cfa62c](https://github.com/rsvalerio/ops/commit/2cfa62ce89e0c1617b7fa1115821699e677152cb)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close review request 2026-11-18 - ([e1e5b1a](https://github.com/rsvalerio/ops/commit/e1e5b1a2a5e9b2a2c494cc1e7c66f83f270ab9b5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 28 - ([80ae9b5](https://github.com/rsvalerio/ops/commit/80ae9b52a3a3b1d81b782486f840f34701051ccd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) sync mise template pins with the 1.100 toolchain - ([5d0129b](https://github.com/rsvalerio/ops/commit/5d0129b8a859ed5eb1e862c91a027a7c4103c0f0)) - [@rsvalerio](https://github.com/rsvalerio)
- update rust version - ([ea50cb3](https://github.com/rsvalerio/ops/commit/ea50cb3137eefca6ddfac9a80225e80bcc010e78)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.6](https://github.com/rsvalerio/ops/compare/e16da18ac6d14cbf2ba14ad0d1e955a1e1b5eacc..v0.94.6) - 2026-11-21
#### 🐛 Bug Fixes
- (**cli**) build the lock test's pty helpers on macOS - ([6eed649](https://github.com/rsvalerio/ops/commit/6eed64983c1661b802943f928d0e9d449eb2ebbf)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**clippy**) describe the single missing-docs rustdoc run - ([ce623a6](https://github.com/rsvalerio/ops/commit/ce623a667331c355e693978b6247b8eda2b0c547)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**verify**) run missing-docs and public-docs as one cargo doc each - ([e16da18](https://github.com/rsvalerio/ops/commit/e16da18ac6d14cbf2ba14ad0d1e955a1e1b5eacc)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.5](https://github.com/rsvalerio/ops/compare/f8e0346a8241b24cac7140221b1bd8c6a574081c..v0.94.5) - 2026-11-21
#### 🐛 Bug Fixes
- (**runner**) relay a terminal hangup that killed a raw step so closing the terminal ends the run - ([8a19921](https://github.com/rsvalerio/ops/commit/8a19921d83515dc794e9361c42aedaee694574a7)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**text-fixers**) stop public docs linking private items and gate text-fixers and config-checkers on public-only rustdoc - ([f8e0346](https://github.com/rsvalerio/ops/commit/f8e0346a8241b24cac7140221b1bd8c6a574081c)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 41 - ([af2ae49](https://github.com/rsvalerio/ops/commit/af2ae494d35e761117c2e033770f6e0e59e89865)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 40 - ([19e916c](https://github.com/rsvalerio/ops/commit/19e916c6e4f32453812437327bbe620b137dbf7f)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.4](https://github.com/rsvalerio/ops/compare/4c84dc64c0ff4bcfe7ac463261880685467a7049..v0.94.4) - 2026-11-21
#### 🐛 Bug Fixes
- (**runner**) close the raw foreground hand-off's timeout and job-control gaps - ([ee81fd4](https://github.com/rsvalerio/ops/commit/ee81fd4b48ffe9fe62ffdfbc4a23955ea6493877)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) tear down raw steps' process trees via a foreground hand-off - ([0455a24](https://github.com/rsvalerio/ops/commit/0455a24fa7ab2af323dcb364a3052ddd8fb86d0c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**verify**) add public-only rustdoc gates for ops-about, ops-extension and ops-rust-foundation - ([4c84dc6](https://github.com/rsvalerio/ops/commit/4c84dc64c0ff4bcfe7ac463261880685467a7049)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) record wave-28 re-triage of TASK-2866 into wave 39 - ([799705c](https://github.com/rsvalerio/ops/commit/799705c783ee35f8061ac83b6dcc00210caa684e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 39 - ([090c838](https://github.com/rsvalerio/ops/commit/090c8385d48e29ec70170d1614148f5504e5b966)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 38 - ([87ac86f](https://github.com/rsvalerio/ops/commit/87ac86f05d6409296503a24ffd63f65062a2a0d6)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.3](https://github.com/rsvalerio/ops/compare/f00cdd0f0537b98dcd65d944e4701c0825f5e9bc..v0.94.3) - 2026-11-20
#### 🐛 Bug Fixes
- (**about-java**) split elements glued to the pom project opener so containers never fill project scalars - ([727f7ae](https://github.com/rsvalerio/ops/commit/727f7ae9f23153acdf136bb9b3d6ef4eeaff231a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) link every wave member before printing progress - ([e2f11ec](https://github.com/rsvalerio/ops/commit/e2f11ec83165fbbdabc79e9f8e72b8d7d05b4176)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) take the spawn lock for every spawn and ban unlocked spawns - ([c55fddd](https://github.com/rsvalerio/ops/commit/c55fddd79a4f06993195c72b1e654aa33852d245)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) refuse an unrepresentable workspace path before sidecar ingestors run their tool - ([abb3125](https://github.com/rsvalerio/ops/commit/abb312526502b1037f08e1e63989559f8e7c4265)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- stop public item docs linking private items - ([41bfb35](https://github.com/rsvalerio/ops/commit/41bfb358526bf90aa0b61af74a2fa45e4aea8563)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cli**) fail when a workspace member drops the workspace rust-version - ([b59422d](https://github.com/rsvalerio/ops/commit/b59422d53b0a829758078c5aed6939930483af4c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) read cargo config layers through ops_core capped following read - ([6fb85cf](https://github.com/rsvalerio/ops/commit/6fb85cfa73fd83721ca6f3710238b62839c9a09d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) warm about providers via shared provider name constants - ([e4ab809](https://github.com/rsvalerio/ops/commit/e4ab809555b424c7f3529c1821c611051d5e0218)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 37 - ([3ded629](https://github.com/rsvalerio/ops/commit/3ded62912081f6e8490c2a9042475bd13e73efdc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 33 - ([749a14e](https://github.com/rsvalerio/ops/commit/749a14ebbc33d23e01818e9fa6ae8e481296ab12)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 35 - ([9fb6695](https://github.com/rsvalerio/ops/commit/9fb6695d2f8c12e0bf028505e5332b0d71331efc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 36 - ([1260bb4](https://github.com/rsvalerio/ops/commit/1260bb43098128c921697f292c0f68fa7dcda624)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 34 - ([f62736c](https://github.com/rsvalerio/ops/commit/f62736cd972f32c86d3174c339201fc0e0595f46)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlog tasks - ([61c6f12](https://github.com/rsvalerio/ops/commit/61c6f126c97e4dd26b4fbce6fee09d0a62f13528)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.2](https://github.com/rsvalerio/ops/compare/84dd848ee6d78cf845229654f94ff4b92a502dcd..v0.94.2) - 2026-11-20
#### 🐛 Bug Fixes
- (**about-java**) parse elements glued to the project opener and contain module pom reads - ([7a5e5d9](https://github.com/rsvalerio/ops/commit/7a5e5d9ae9331c9feccdbce87b9ea3ee8e8b99fe)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) keep repository URL queries and fragments verbatim when scrubbing dot segments - ([f8a1761](https://github.com/rsvalerio/ops/commit/f8a1761d8648a64c225d787ac62e75b26b5d3247)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) accept column-0 pnpm sequences and scrub traversal on every repo URL branch - ([2436a9d](https://github.com/rsvalerio/ops/commit/2436a9dfba82f2a796d9fa39f1a3efe63fd0f152)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) report the resolved workspace root as the identity project_root - ([8b57808](https://github.com/rsvalerio/ops/commit/8b57808736bd577a494a640a4eb0f913ccf0f6b0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) contain symlinked literal members and emit one root-member spelling - ([3089102](https://github.com/rsvalerio/ops/commit/308910220312c78a7f758d2350e63fbd4b27cd4e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) treat a doubled marker as an escape only when a brace follows it - ([73e5452](https://github.com/rsvalerio/ops/commit/73e545240b1daf7e66f65d5310bc0ab8d01bda21)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) skip comments inside template interpolations when tracking braces - ([57edaba](https://github.com/rsvalerio/ops/commit/57edaba5a9b50d99885c81e7070dd6bf83f4c1cd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) drop over-cap required_version instead of truncating, and track template interpolations inside quoted strings - ([f10dabf](https://github.com/rsvalerio/ops/commit/f10dabf6b315b9e861bf11067777b130f780c341)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) track multi-line array depth so array rows never end the root table or read as headers - ([037b2dc](https://github.com/rsvalerio/ops/commit/037b2dc47d5e11e06a7fe9e3e3e88ce90491b7c2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) detect a workspace declared as a root-table key and pin the symlink-loop error variant - ([97c8cb9](https://github.com/rsvalerio/ops/commit/97c8cb92de1d25ed711d9acf1c6b09d34398fd55)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) follow cargo's default-features inheritance, keep undeclared authors inherited, serialise kebab-case keys - ([d5252ce](https://github.com/rsvalerio/ops/commit/d5252ce4a01214e79372822f59aefb814b7c1071)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-update**) accept cargo's latest-version and MSRV notes on every action line - ([6876c95](https://github.com/rsvalerio/ops/commit/6876c95b6065dbb445888885c8bc924008ab8c69)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-coderabbit-tasks**) keep a closed stdout after a landed commit from reading as a failed commit - ([baf3939](https://github.com/rsvalerio/ops/commit/baf3939a057db3f70bebde409664213da368156a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-coderabbit-tasks**) record a filed task id before reporting it so a closed stdout cannot strand it - ([87672a9](https://github.com/rsvalerio/ops/commit/87672a95332f1a9be3026e898d8c55a6a2f7494f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-coderabbit-tasks**) commit filed findings on failure, release signal handlers, validate paths by component - ([1a1d6d1](https://github.com/rsvalerio/ops/commit/1a1d6d176741dbb160d274f31acf6e7fd9eecd57)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) cap the git diff stderr drain and document HasStagedFilesError - ([dc41d3b](https://github.com/rsvalerio/ops/commit/dc41d3b5b7104f76eddd0f7c4262374fdece5727)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) stop find_git_dir at a refused .git entry and cap the pointer read - ([c07172b](https://github.com/rsvalerio/ops/commit/c07172b72b3511d8667463586ae6b1bf88b66f01)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-push**) require the (delete) marker for deletions and pin the capture budget - ([627e811](https://github.com/rsvalerio/ops/commit/627e81114c5578d632ad860547d757fa665b1bda)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-foundation**) escape quotes and backslashes in quoted key segments so a waiver never spans directories - ([6ff65f9](https://github.com/rsvalerio/ops/commit/6ff65f99d9c67d124fd9719e2a219b9446362442)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-foundation**) match waivers by whole file and key segment, refuse members outside the repo - ([3945821](https://github.com/rsvalerio/ops/commit/39458213864a8ef90990de45b03dd247eac69cef)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) warn when the partial llvm-cov report fails to parse - ([20898e6](https://github.com/rsvalerio/ops/commit/20898e67bd6f7619c2bb533935bb8c69b46a2f7b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tfplan**) fail closed on empty resource actions, reject terraform-mode flags under --json-file, report signal kills, validate env overrides, and type the table knobs - ([9b833b3](https://github.com/rsvalerio/ops/commit/9b833b353e2e2cb1d9d3350c1a2dd09d81bec5fa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) enforce the byte cap on the opened file and drop tests that cover nothing of tokei - ([b2f8d74](https://github.com/rsvalerio/ops/commit/b2f8d74c1aa3ee0c5a5d0552ec81205bef2335ae)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**rust-loc**) size the capped source buffer from the measured file length - ([a877cd2](https://github.com/rsvalerio/ops/commit/a877cd2bf9f3d7a70e08ff6d35aa33e48a701c71)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**about-rust**) keep cache docs to the end-state contract and fix the coverage locking doc - ([92bda89](https://github.com/rsvalerio/ops/commit/92bda893dc4a7487fdab3be26a88a564218236d3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) move the load_coverage IngestDir rationale out of its Errors section - ([c1acb6e](https://github.com/rsvalerio/ops/commit/c1acb6ebe98092421889aa1f163ec5345099fd74)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**about-node**) share identity setup and drop stale cast-lint allows - ([35353ce](https://github.com/rsvalerio/ops/commit/35353ced0242e2ce80c99f37fa4c49525b59b06b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) inline the marker in the three-marker format string - ([dd85da5](https://github.com/rsvalerio/ops/commit/dd85da5cdd4c14206043083a593a4fdbad7af511)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) drop find_git_dir tests duplicated from ops-hook-common - ([51702ab](https://github.com/rsvalerio/ops/commit/51702abd4e07a0052c0a19a7739f60f5de3c95ca)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) require every concurrent legacy-hook upgrade to succeed - ([c1867a5](https://github.com/rsvalerio/ops/commit/c1867a58891a43684ad04e0d1dccdf66b5cdfd2c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) move staged-files probe tests next to the probe and run git hermetically - ([7f87d59](https://github.com/rsvalerio/ops/commit/7f87d59b360fa2e224964ea666d1cf802722757e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hooks**) isolate sibling hook-crate shell tests from inherited bypass (#148) - ([1d178d1](https://github.com/rsvalerio/ops/commit/1d178d12adfb08cb0a612b7a69980bda1d007e21)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-foundation**) cover the scaffold guard with a symlinked member manifest - ([9cd1539](https://github.com/rsvalerio/ops/commit/9cd15394f6f839b4b069c80472534df3007f4d1c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) compare coverage_files readback values column by column - ([24acb9a](https://github.com/rsvalerio/ops/commit/24acb9a73b59372e9fe36d3cc1d080450fc502a5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) drop the view test that asserts the SQL literal back to itself - ([57dce17](https://github.com/rsvalerio/ops/commit/57dce178290a2e696c6515424e2b1068ead4c144)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**deny**) ignore unmaintained chrono advisories, drop unused licenses - ([400629b](https://github.com/rsvalerio/ops/commit/400629b8c63121115426bd65587c32274895d0d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump syn from 2.0.119 to 3.0.3 (#153) - ([3f1626e](https://github.com/rsvalerio/ops/commit/3f1626ef6d32c625088c926aad0c455cc38d1467)) - dependabot[bot], dependabot[bot]
- (**deps**) bump toml_edit (#151) - ([efa5bb9](https://github.com/rsvalerio/ops/commit/efa5bb96f923cee090ea37940b04f90cdd37a8fb)) - dependabot[bot], dependabot[bot]
- (**deps**) bump linkme from 0.3.37 to 0.3.38 (#152) - ([c0b86d0](https://github.com/rsvalerio/ops/commit/c0b86d03cd5616177c851cf46ccf7aab5caf4321)) - dependabot[bot], dependabot[bot]
- (**deps**) bump tokio from 1.53.3 to 1.54.1 (#154) - ([342e8af](https://github.com/rsvalerio/ops/commit/342e8af35f85fa7db1804fe897e728bd8a2ec6e1)) - dependabot[bot], dependabot[bot]
- (**deps**) bump jdx/mise-action from 5.2.7 to 5.2.8 (#150) - ([be3c504](https://github.com/rsvalerio/ops/commit/be3c5047564633d8ed94c64b66aea39ec27f40a1)) - dependabot[bot], dependabot[bot]
- (**deps**) bump clap from 4.6.5 to 4.6.7 (#155) - ([cf7a4c9](https://github.com/rsvalerio/ops/commit/cf7a4c94f58552a24839bf1180e8afe59c61bb04)) - dependabot[bot], dependabot[bot]
- (**deps**) drop unused ops-sqlite and silence cargo-machete false positives - ([d951e82](https://github.com/rsvalerio/ops/commit/d951e823e5bdeafe8ee3407f1019e7d034b4a7f5)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about-python**) drop tautological provider_name test and restate normalize_urls doc - ([957fc70](https://github.com/rsvalerio/ops/commit/957fc70c8a6fd41dc4d3113200e09dac98d87b28)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) key the metadata cache on the producer's constant and inject the rustc probe - ([099b718](https://github.com/rsvalerio/ops/commit/099b71844bfc7636b1f3de247d24d6f62cc2fd35)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) split the HCL scanner and filesystem discovery out of lib.rs - ([ab54109](https://github.com/rsvalerio/ops/commit/ab54109979baeb73b538051705255fe82bd7ad79)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) move date handling from chrono to jiff (#149) - ([0709550](https://github.com/rsvalerio/ops/commit/0709550969d55dd3e1f9ce0b8d458be2f476008a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) move date handling from chrono to jiff - ([32937c5](https://github.com/rsvalerio/ops/commit/32937c5c7e1e751656bed94256a60bc11389b8d8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) shape interpret_deny_output like its siblings and keep parsers crate-private - ([278625f](https://github.com/rsvalerio/ops/commit/278625f262125c25db514b61483eca0187804dff)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) file tokei FIFO-open residual found during code-review run - ([d84905f](https://github.com/rsvalerio/ops/commit/d84905fbfd3a18afb531a7e001c3893eb1a743e5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 24 - ([7c5e74e](https://github.com/rsvalerio/ops/commit/7c5e74e0c6c5d38604268427e9614fc4b2159273)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 20 - ([5b2362d](https://github.com/rsvalerio/ops/commit/5b2362d5cbbce78645a290e98aa4cda467b45d20)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 26 - ([6f29828](https://github.com/rsvalerio/ops/commit/6f29828285da02f223e3e82c3911206410fd0764)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 19 - ([e62f450](https://github.com/rsvalerio/ops/commit/e62f450c619935e50d35b2fc2bc490beeac8f25d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 18 - ([36b4dfa](https://github.com/rsvalerio/ops/commit/36b4dfa88457a33322fd6be469138042291776b0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 16 - ([4df841a](https://github.com/rsvalerio/ops/commit/4df841ac3f18b3760a47c200d1454b12458a55e9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 14 - ([45e0b42](https://github.com/rsvalerio/ops/commit/45e0b420759a314f6ca6ef8cf269152326324a59)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 15 - ([3d43d0f](https://github.com/rsvalerio/ops/commit/3d43d0f1d4a9c435d7151fea8837ac41340a5b1e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 13 - ([6f485a6](https://github.com/rsvalerio/ops/commit/6f485a62f907d05e9909152fc8b6ce363a9db786)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 25 - ([2ba6a10](https://github.com/rsvalerio/ops/commit/2ba6a1044be26da33f4d6edb5aba41dac00d7938)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 12 - ([26f4868](https://github.com/rsvalerio/ops/commit/26f4868ec24226545cb06f0996fd96950cb3de3a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.1](https://github.com/rsvalerio/ops/compare/aef89ef058cd6e481a17e453a52483b8411c7c1a..v0.94.1) - 2026-11-14
#### 🐛 Bug Fixes
- (**backlog**) bound the staging name to NAME_MAX for long task file names (#146) - ([b09f6a5](https://github.com/rsvalerio/ops/commit/b09f6a577336311aabce02c9aec3c0a4060dcd8e)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- update backlog tasks - ([8eaea0d](https://github.com/rsvalerio/ops/commit/8eaea0dac53ae81f767edfcaa0bcddc3a0c27578)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlog tasks - ([aef89ef](https://github.com/rsvalerio/ops/commit/aef89ef058cd6e481a17e453a52483b8411c7c1a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.94.0](https://github.com/rsvalerio/ops/compare/c3323bdfaeda4e24a54808fe1003badee53a9abf..v0.94.0) - 2026-11-14
#### 🚀 Features
- (**backlog**) print the bird's-eye overview on bare ops backlog (#145) - ([c3323bd](https://github.com/rsvalerio/ops/commit/c3323bdfaeda4e24a54808fe1003badee53a9abf)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.93.0](https://github.com/rsvalerio/ops/compare/b2e2509c215d702851908a3d0a25a87895f156b7..v0.93.0) - 2026-11-14
#### 🚀 Features
- (**backlog**) accept task <id> shorthand and add task create --parent (#144) - ([32f11e1](https://github.com/rsvalerio/ops/commit/32f11e1f0e38c4f5e0ab11aee0076f3b7f79a7f1)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**deps**) bump jdx/mise-action from 5.2.6 to 5.2.7 (#138) - ([13f50f0](https://github.com/rsvalerio/ops/commit/13f50f04b143420706cd0ff39a154f50b68e279e)) - dependabot[bot], dependabot[bot], [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump comfy-table from 7.2.2 to 8.0.1 (#143) - ([9db118d](https://github.com/rsvalerio/ops/commit/9db118d388495a6973d5753973adcc775a739bbc)) - dependabot[bot], dependabot[bot], [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump toml from 1.1.4+spec-1.1.0 to 1.1.6+spec-1.1.0 (#142) - ([e68b8e6](https://github.com/rsvalerio/ops/commit/e68b8e644acf62f93fa6ee3273628864cfddf656)) - dependabot[bot], dependabot[bot]
- (**deps**) bump shlex from 1.3.0 to 2.0.1 (#141) - ([2371e89](https://github.com/rsvalerio/ops/commit/2371e890e403c62f31a311e7855988e5adf20da2)) - dependabot[bot], dependabot[bot]
- (**deps**) bump json5 from 0.4.1 to 1.3.7 (#140) - ([4ec6394](https://github.com/rsvalerio/ops/commit/4ec639469f52341bcd3536f7eeacdca2bf65f054)) - dependabot[bot], dependabot[bot]
- (**deps**) bump signal-hook from 0.3.18 to 0.4.6 (#139) - ([8e5f153](https://github.com/rsvalerio/ops/commit/8e5f1533b8ec98f806e7358f45e4000f6816a572)) - dependabot[bot], dependabot[bot]
- (**deps**) bump actions-rust-lang/setup-rust-toolchain (#137) - ([6132a8d](https://github.com/rsvalerio/ops/commit/6132a8dd8cfe60e556261ae6112a81ef687ceb4e)) - dependabot[bot], dependabot[bot]
- (**deps**) bump rusqlite 0.37 to 0.41 for RUSTSEC-2026-0459 (#136) - ([ac35876](https://github.com/rsvalerio/ops/commit/ac35876401d364c530e640473d0f550747150427)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump config from 0.15.25 to 0.15.27 (#130) - ([fb41621](https://github.com/rsvalerio/ops/commit/fb41621058369ccec1f96925fd3cf9adfd94466d)) - dependabot[bot], dependabot[bot]
- (**deps**) bump bitflags from 2.13.1 to 2.13.2 (#133) - ([6ac290c](https://github.com/rsvalerio/ops/commit/6ac290c048e28eb2302a34750741d71655242067)) - dependabot[bot], dependabot[bot]
- (**deps**) bump ignore from 0.4.32 to 0.4.34 (#132) - ([40d21a9](https://github.com/rsvalerio/ops/commit/40d21a945d36eb70308323678dac22829529096d)) - dependabot[bot], dependabot[bot]
- (**deps**) bump libc from 0.2.189 to 0.2.191 (#129) - ([0c00163](https://github.com/rsvalerio/ops/commit/0c00163d7898c821377aa1c71c0a488d51c2948f)) - dependabot[bot], dependabot[bot]
- (**deps**) bump unicode-width from 0.2.2 to 0.2.3 (#131) - ([384ee80](https://github.com/rsvalerio/ops/commit/384ee8054fe37159202dbcb0e037a488fd311f46)) - dependabot[bot], dependabot[bot]
- (**deps**) bump jdx/mise-action from 5.2.3 to 5.2.6 (#134) - ([8a0e9cb](https://github.com/rsvalerio/ops/commit/8a0e9cb8192bb7e2990eb616c40cd38a02ce1a65)) - dependabot[bot], dependabot[bot]
- (**deps**) bump actions-rust-lang/setup-rust-toolchain from 1.17.0 to 2.0.0 (#128) - ([0fb4c8f](https://github.com/rsvalerio/ops/commit/0fb4c8fadaa610709c091fa9271e49f8a77392da)) - dependabot[bot], dependabot[bot], [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) dedupe helpers and cut repeated work (#135) - ([9b9d15b](https://github.com/rsvalerio/ops/commit/9b9d15b6b5a2bf2e0616c6b3e55dc658cd088151)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2343, lint-actions gate landed via #81 - ([b7efef7](https://github.com/rsvalerio/ops/commit/b7efef7b1d25c2f25e5989b03b9245782d4bf6e2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2329, forge rust-ci CI green in #81 - ([b6ad6d2](https://github.com/rsvalerio/ops/commit/b6ad6d2987696cf2166cc73ea58dde7a8f552c9b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2330, rustfmt drift resolved in v0.91.0 - ([32b8bcb](https://github.com/rsvalerio/ops/commit/32b8bcbb9efa450339ec1f66b74520091266db51)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) pin ops 0.92.0 in mise.toml - ([b2e2509](https://github.com/rsvalerio/ops/commit/b2e2509c215d702851908a3d0a25a87895f156b7)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.92.0](https://github.com/rsvalerio/ops/compare/30cdb92f1480c2e8dcc9ea576f98f6f836623758..v0.92.0) - 2026-11-02
#### 🚀 Features
- (**cli**) add ops check-workspaces for nested lock and lints drift - ([d7c2d04](https://github.com/rsvalerio/ops/commit/d7c2d04551abba2345a246f1f4f19384e139cc16)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) add [cargo] lint_exemptions for nested-workspace lint policy - ([6b39154](https://github.com/rsvalerio/ops/commit/6b391545ab818b2ad159ebbab809c72b18808f20)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) refuse a symlinked lockfile or manifest before reading - ([c19a612](https://github.com/rsvalerio/ops/commit/c19a61286b1ee36c3afef76b0af42a1fd744f697)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) compare check-cfg lists as sets, not by order - ([692a55c](https://github.com/rsvalerio/ops/commit/692a55c925fc69372c31a70a8d82dd65735bc30c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) carry extra lint fields into the policy comparison, exercise the symlink guard - ([2604508](https://github.com/rsvalerio/ops/commit/260450874b31cabe30097056caf67af78867ae73)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) address review: builtin registration, dep renames, symlinks, lint policies - ([a9c9f8f](https://github.com/rsvalerio/ops/commit/a9c9f8f4455abfe025ccee5e6fcaf28dd17bd03a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cli**) classify check-workspaces under --dry-run - ([0efb7dc](https://github.com/rsvalerio/ops/commit/0efb7dca8f8e950347a5735d5ce2bef7f2e47811)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2658, check-workspaces shipped - ([c265dd0](https://github.com/rsvalerio/ops/commit/c265dd0e375854a1928de24ead72a9342b7df4d2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2654, ops semver exercised for real - ([8295394](https://github.com/rsvalerio/ops/commit/82953944cd6227efdaac8f0ce631159dd3a1aa77)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2636, file phase 2 as TASK-2658 - ([30cdb92](https://github.com/rsvalerio/ops/commit/30cdb92f1480c2e8dcc9ea576f98f6f836623758)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.91.0](https://github.com/rsvalerio/ops/compare/9f0c13d01c2206a37716d64cf0984c8a7d535dd3..v0.91.0) - 2026-11-01
#### 🚀 Features
- (**config**) track config values and all mise pin locations - ([8ac5f02](https://github.com/rsvalerio/ops/commit/8ac5f021b1d2a66b912dac58587018af03e063e4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add OPS_BIN builtin for re-invoking the running ops from config - ([a439bf3](https://github.com/rsvalerio/ops/commit/a439bf3b54f6e5800a79d54c40854841616dac45)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**config**) count only the value in effect across config files - ([316447c](https://github.com/rsvalerio/ops/commit/316447c12d1ccb70c477f9a403a84ce745901d17)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) report unreadable mise pin locations instead of skipping the check - ([cfc58a4](https://github.com/rsvalerio/ops/commit/cfc58a4dd91cf51b0fd5176f448c2fc54ad23553)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) settle sibling-wave code under the doc-ids gate and rustfmt Max - ([8a3bf2a](https://github.com/rsvalerio/ops/commit/8a3bf2a0171693d658abf04feceddeb621e4fa58)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**runner**) record why plan-less commands skip after-name validation - ([dcb6a5a](https://github.com/rsvalerio/ops/commit/dcb6a5ad5531d761f1eadc2ce0c118665b2a0886)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) drop task and review-rule ids from doc comments - ([92a8dc3](https://github.com/rsvalerio/ops/commit/92a8dc3bba8cdf48b3cf5e599be2310747bad04e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**ops**) run doc-ids as part of verify - ([f133f55](https://github.com/rsvalerio/ops/commit/f133f55c3bce774189171bd73c1c2aeecf183b98)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**foundation**) parse the ops pin with OpsVersion - ([7e8f90b](https://github.com/rsvalerio/ops/commit/7e8f90b5e9a4087f35d756c6e239fbd1a4c3e222)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 80 - ([e4e4938](https://github.com/rsvalerio/ops/commit/e4e4938cb3b7b44d1a669b7d877e0a53f6d8ee32)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 78 - ([51fa3bc](https://github.com/rsvalerio/ops/commit/51fa3bca8fbd8a26b2aa2b1cd8836d6fdf92fb92)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 79 - ([f271a6f](https://github.com/rsvalerio/ops/commit/f271a6face6ab091dc868236308ec0687d93b735)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2328 and wave35 after forge#35 - ([115875f](https://github.com/rsvalerio/ops/commit/115875f866e8929af9c6178be3d9a85067e62810)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) pin ops 0.90.1 in mise.toml (#122) - ([9f0c13d](https://github.com/rsvalerio/ops/commit/9f0c13d01c2206a37716d64cf0984c8a7d535dd3)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🎨 Styling
- (**workspace**) adopt rustfmt.toml and reformat the tree - ([0c670f5](https://github.com/rsvalerio/ops/commit/0c670f563a6fdfe1f6cd26894898eafdbdeb8f62)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.90.1](https://github.com/rsvalerio/ops/compare/17dbf6f83da4216ebc8881f6628ef81a4f5e5bb8..v0.90.1) - 2026-11-01
#### 🐛 Bug Fixes
- (**release**) build aarch64-apple-darwin on macos-15 (#121) - ([58bbe68](https://github.com/rsvalerio/ops/commit/58bbe6823e2fedee647cf5ea3650b4c35e2e4030)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.90.0](https://github.com/rsvalerio/ops/compare/7ed6e625f7ff61478933c8f95abfc20ff5917190..v0.90.0) - 2026-10-31
#### 🚀 Features
- (**config**) drop test-doc from the default Rust verify (#119) - ([7ed6e62](https://github.com/rsvalerio/ops/commit/7ed6e625f7ff61478933c8f95abfc20ff5917190)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.89.0](https://github.com/rsvalerio/ops/compare/922f71f652c7261a022a5cbaebe60b31937a9cca..v0.89.0) - 2026-10-29
#### 🚀 Features
- (**config**) run doctests in the default Rust verify (#118) - ([0c6ceed](https://github.com/rsvalerio/ops/commit/0c6ceedf53b381f823de229fa86b76fe4930c98f)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**deps**) bump actions/checkout from 6.1.0 to 7.0.1 (#113) - ([56aeaaa](https://github.com/rsvalerio/ops/commit/56aeaaa0c8c03dfd1078917e568be1b1054b87ce)) - dependabot[bot], dependabot[bot]
- (**deps**) bump actions/create-github-app-token from 3.2.0 to 3.3.0 (#109) - ([5c8d1fe](https://github.com/rsvalerio/ops/commit/5c8d1fe9799b70b2a75a3993113b40e3e8d07d6e)) - dependabot[bot], dependabot[bot], [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump actions/download-artifact from 7.0.0 to 8.0.2 (#108) - ([c8638c3](https://github.com/rsvalerio/ops/commit/c8638c3b1ccddd4d29fa5fe104e429574cce4e6d)) - dependabot[bot], dependabot[bot], [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump actions/upload-artifact from 6.0.0 to 7.0.2 (#107) - ([529abd6](https://github.com/rsvalerio/ops/commit/529abd629bb26d5e1fe615a8bb97e8be6c0a770b)) - dependabot[bot], dependabot[bot], [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump unicode-ident from 1.0.24 to 1.0.27 (#116) - ([aee0d45](https://github.com/rsvalerio/ops/commit/aee0d451216d85c4406b0f8c56760bf06cfcb874)) - dependabot[bot], dependabot[bot]
- (**deps**) bump sha2 from 0.10.9 to 0.11.1 (#115) - ([94f9ace](https://github.com/rsvalerio/ops/commit/94f9ace02710890a2e4fe1e2bfd9bfe228b838a2)) - dependabot[bot], dependabot[bot]
- (**deps**) bump indexmap from 2.14.0 to 2.14.2 (#114) - ([3989783](https://github.com/rsvalerio/ops/commit/3989783693382c4fbd8810f4ae846982518c7ff5)) - dependabot[bot], dependabot[bot]
- (**deps**) bump jdx/mise-action from 4.3.0 to 5.2.3 (#112) - ([0c17588](https://github.com/rsvalerio/ops/commit/0c1758892fb3ed802e1df27951037c6abb2a8347)) - dependabot[bot], dependabot[bot]
- (**deps**) bump ignore from 0.4.31 to 0.4.33 (#111) - ([06b13a4](https://github.com/rsvalerio/ops/commit/06b13a42da5fa2f6f4859c9a70d605a1a97626cc)) - dependabot[bot], dependabot[bot]
- (**deps**) bump serde_json from 1.0.151 to 1.0.154 (#110) - ([922f71f](https://github.com/rsvalerio/ops/commit/922f71f652c7261a022a5cbaebe60b31937a9cca)) - dependabot[bot], dependabot[bot]

- - -

## [v0.88.1](https://github.com/rsvalerio/ops/compare/91df3ef39d34f9f2b779d20bfd6017c21be24d8a..v0.88.1) - 2026-10-28
#### 🐛 Bug Fixes
- (**lock**) fail a zero timeout before polling - ([6bd277a](https://github.com/rsvalerio/ops/commit/6bd277a9467920246cffcde5d1a86aecb5f54525)) - [@rsvalerio](https://github.com/rsvalerio)
- (**lock**) catch SIGINT/SIGTERM from before the lock is taken - ([972b0d6](https://github.com/rsvalerio/ops/commit/972b0d67876dba3277d4a30798342bf59772806b)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**lock**) check the zero-timeout poll on a paused clock - ([d583959](https://github.com/rsvalerio/ops/commit/d583959018d86efe6bf72ebebcc3204390d159c0)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add TASK-2643 for the lock signal race - ([65b8693](https://github.com/rsvalerio/ops/commit/65b8693210531e8b88e622382c356ec6e66522e8)) - [@rsvalerio](https://github.com/rsvalerio)
- add dependabot version updates (cargo, github-actions) - ([91df3ef](https://github.com/rsvalerio/ops/commit/91df3ef39d34f9f2b779d20bfd6017c21be24d8a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.88.0](https://github.com/rsvalerio/ops/compare/0ccceb232472bec7499412e195bd3eca5c000768..v0.88.0) - 2026-10-27
#### 🚀 Features
- (**cargo-toml**) detect cargo workspaces nested in a project - ([3871f7d](https://github.com/rsvalerio/ops/commit/3871f7de0a35519517fb34217c182a13602912f0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) run the workspace-wide Rust defaults over [cargo] workspaces - ([b7e6a47](https://github.com/rsvalerio/ops/commit/b7e6a4778c835530304fbd1adbeff0c56c6a7789)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) report every configured cargo workspace - ([150ab01](https://github.com/rsvalerio/ops/commit/150ab0142ca7f27f84d5ac64e56c9fb17bc4ef8d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**explain**) name each matrix cell in the text plan - ([e78976d](https://github.com/rsvalerio/ops/commit/e78976d4cff0cc5504f37d0e787f278546877170)) - [@rsvalerio](https://github.com/rsvalerio)
- (**init**) write detected cargo workspaces and check them for drift - ([9d0dbdb](https://github.com/rsvalerio/ops/commit/9d0dbdb52939c3abe9c07922ee972a0fa04f3394)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cargo-toml**) resolve each package to its nearest enclosing workspace - ([33abd57](https://github.com/rsvalerio/ops/commit/33abd570741cf9baaf9d554025336ce5e08154d7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) count members of a nested workspace as part of it - ([9598889](https://github.com/rsvalerio/ops/commit/959888997bfdd36c188a4ffdf55cd6d4cda9252e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) expand verbatim default copies and refuse workspace symlinks out of the project - ([13af416](https://github.com/rsvalerio/ops/commit/13af416151b9963db57dd0d5ae6ffe4871411ffa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**init**) escape control characters in generated workspace comments - ([0b07ceb](https://github.com/rsvalerio/ops/commit/0b07ceb678182d354fcc3ed8ec21fd7714a69a61)) - [@rsvalerio](https://github.com/rsvalerio)
- (**init**) make the non-rust workspace stub const for default-feature clippy - ([6356eb1](https://github.com/rsvalerio/ops/commit/6356eb13f81d373505f97aee14779b238cc5d676)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- describe [cargo] workspaces and their detection - ([3263a88](https://github.com/rsvalerio/ops/commit/3263a8834e1101e494b17344bb1995807318868d)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) record TASK-2636 and TASK-2642 progress - ([cb995ae](https://github.com/rsvalerio/ops/commit/cb995ae09a106a8fa14470e65bba34c7d5fa7c2a)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlogs tasks - ([0ccceb2](https://github.com/rsvalerio/ops/commit/0ccceb232472bec7499412e195bd3eca5c000768)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.87.0](https://github.com/rsvalerio/ops/compare/28e8567ebbf31ff91bf8c2b8a67bc800e4c5c595..v0.87.0) - 2026-10-26
#### 🚀 Features
- (**theme**) wrap the plan header to the terminal width - ([28e8567](https://github.com/rsvalerio/ops/commit/28e8567ebbf31ff91bf8c2b8a67bc800e4c5c595)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**theme**) clamp narrow plan headers and keep commas on truncated ids - ([622cb4f](https://github.com/rsvalerio/ops/commit/622cb4fb337c1a097fd9dd522864dda545c5845d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**design-system**) describe plan header wrapping - ([c7fcd49](https://github.com/rsvalerio/ops/commit/c7fcd496fa08ae50c0d4cb6e732797eedbaa8209)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.86.0](https://github.com/rsvalerio/ops/compare/b5cfb94d2f7844d8685ea924c1b37d2aa7c6ec5a..v0.86.0) - 2026-10-25
#### 🚀 Features
- (**config**) append args set beside clone to the source's args - ([6cdd9f9](https://github.com/rsvalerio/ops/commit/6cdd9f98a914b84545e1ca2fc5516e1d7bb3ca66)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**deps**) bump tokio to 1.54.1 for RUSTSEC-2026-0386 - ([b3f6888](https://github.com/rsvalerio/ops/commit/b3f6888b0fc38c7de2193c6353b29e8731bdb22b)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**theme**) add the theme design systems and a generator for their specimens - ([b5cfb94](https://github.com/rsvalerio/ops/commit/b5cfb94d2f7844d8685ea924c1b37d2aa7c6ec5a)) - [@rsvalerio](https://github.com/rsvalerio)
- describe args beside clone - ([c5a2dc7](https://github.com/rsvalerio/ops/commit/c5a2dc72a584ad9ec10faec97a89c52fdce49a46)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**theme**) test the design_specimens generator and close its CSS gaps - ([d916edd](https://github.com/rsvalerio/ops/commit/d916edd5408e0e24c9b31a805e97edc3470fd228)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.85.1](https://github.com/rsvalerio/ops/compare/70147f62e69b2ed9fbe73f3a6267b28afb675b74..v0.85.1) - 2026-10-24
#### 🐛 Bug Fixes
- (**deps**) update tokio to 1.53.3 for RUSTSEC-2026-0386 - ([55246de](https://github.com/rsvalerio/ops/commit/55246de052bf5834991b2ce07edb6af1a01053f2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) keep hour-long running rows within the column budget - ([34b2505](https://github.com/rsvalerio/ops/commit/34b2505fd575b4fbf0ed9058dde0e9df31e6d681)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) keep compact, classic and flux running rows within the column budget - ([70147f6](https://github.com/rsvalerio/ops/commit/70147f62e69b2ed9fbe73f3a6267b28afb675b74)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- add the new option  to the default file - ([3c0ca2d](https://github.com/rsvalerio/ops/commit/3c0ca2d9e3b98d20029fddb807ab55884b0e8011)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.85.0](https://github.com/rsvalerio/ops/compare/dd11b369b07b6794e27dd75b7ea8e8027e110a23..v0.85.0) - 2026-10-22
#### 🚀 Features
- (**run**) force raw mode from a command's raw = true config flag - ([dd11b36](https://github.com/rsvalerio/ops/commit/dd11b369b07b6794e27dd75b7ea8e8027e110a23)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**run**) dry-run raw warning reflects only the CLI flag - ([f3b8531](https://github.com/rsvalerio/ops/commit/f3b85315d4d849938313f2195f2274c56b0992ec)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- describe the per-command raw = true flag - ([0617121](https://github.com/rsvalerio/ops/commit/0617121d9c4b22308270c1657eb1159207f30a47)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.84.0](https://github.com/rsvalerio/ops/compare/2bcff1e53c2c9659ab25aaf25bf5848cd7eea159..v0.84.0) - 2026-10-20
#### 🚀 Features
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**backlog**) work without config or init, make init --ops-toml opt-in - ([26087dd](https://github.com/rsvalerio/ops/commit/26087dd4298b7c68fd1b6a03dfed2b5a667ebe73)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) never bootstrap the tasks tree under the global --dry-run - ([064a8e8](https://github.com/rsvalerio/ops/commit/064a8e846d0604b9d95f5b1fef77ee133b26b85c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**backlog**) describe the no-config flow and the init --ops-toml flag - ([da301de](https://github.com/rsvalerio/ops/commit/da301de465c36b3471894415b70967b271a3dc27)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**backlog**) rename init --backlog.md flag to --backlog-md - ([2bcff1e](https://github.com/rsvalerio/ops/commit/2bcff1e53c2c9659ab25aaf25bf5848cd7eea159)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) file TASK-2635, Rust verify runs no doctests - ([0995c17](https://github.com/rsvalerio/ops/commit/0995c1769fa0fb62da08a7ac1d878af013e56fbc)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.83.0](https://github.com/rsvalerio/ops/compare/1451af5c3c4413c0d7c7ca6aef4adc0c4206ed7f..v0.83.0) - 2026-10-18
#### 🚀 Features
- (**about**) enrich codebase regions and totals from rust-loc - ([c9df78d](https://github.com/rsvalerio/ops/commit/c9df78d554cca102a58b72ccbcea961d76f3dfad)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) render production/test/example split on the about card - ([1451af5](https://github.com/rsvalerio/ops/commit/1451af5c3c4413c0d7c7ca6aef4adc0c4206ed7f)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**about**) document rust-loc sources for loc and file_count - ([5bcce29](https://github.com/rsvalerio/ops/commit/5bcce2911db5ea4a8f04bf2a8a9f1f6f2165a933)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) describe the card's rust-loc codebase split - ([61e01fb](https://github.com/rsvalerio/ops/commit/61e01fb68dbeddda73c9b9d2af5f29039de67795)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.82.0](https://github.com/rsvalerio/ops/compare/68369f32278fd0fe615d383e659a863449364b16..v0.82.0) - 2026-10-17
#### 🚀 Features
- (**backlog**) add create-coderabbit-tasks for whole-crate CodeRabbit reviews - ([d4ff7d2](https://github.com/rsvalerio/ops/commit/d4ff7d2dd9cebe6000beea7b890509e024632322)) - Claude, Claude Opus 5.5
#### 📚 Documentation
- (**about**) strip rule-ID provenance tags from lib, units and manifest_cache - ([8e3d5a5](https://github.com/rsvalerio/ops/commit/8e3d5a567c4a892592568622ce0d4cb44362bf76)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) strip rule-ID provenance prefixes from item and test docs - ([43e84b3](https://github.com/rsvalerio/ops/commit/43e84b3267ee2fecc15be5372611b1f1f81a3c0b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) strip residual provenance tags from comments and test docs - ([f600eb9](https://github.com/rsvalerio/ops/commit/f600eb9a2c00a8aee500fd8a424521418e0713b6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) strip rule-ID tag from the line-comment test doc - ([f71ad2f](https://github.com/rsvalerio/ops/commit/f71ad2f95d79263bcae423ee925ae5151279d336)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) strip rule-ID tags from inline comments and tracing messages - ([59e4854](https://github.com/rsvalerio/ops/commit/59e485423d2b3666abc5e940bd9f47c047ad0953)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**extensions-rust**) name and document the stderr tail-length constants - ([4250ba5](https://github.com/rsvalerio/ops/commit/4250ba5d65014e454edb5b1b786d3e94c0ce19fb)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add TASK-2634 for create-coderabbit-tasks command - ([3582f6c](https://github.com/rsvalerio/ops/commit/3582f6c234350096fe75c394e70c337815247c42)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close TASK-2633 - ([fc2e072](https://github.com/rsvalerio/ops/commit/fc2e072fe9e57e1cfe055113be9b178edc2687b3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 74 - ([307cb5e](https://github.com/rsvalerio/ops/commit/307cb5e81ee301f57758dfd5b6049596369e4581)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage code-review tasks into wave 74 - ([68369f3](https://github.com/rsvalerio/ops/commit/68369f32278fd0fe615d383e659a863449364b16)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.81.0](https://github.com/rsvalerio/ops/compare/0352900933a673031ea3ee3d85ce55a81b55ea4a..v0.81.0) - 2026-10-11
#### 🚀 Features
- (**ops-tfplan**) derive Debug and Clone for ClassifiedChange - ([8baf98b](https://github.com/rsvalerio/ops/commit/8baf98b771da6935e20cc25603d376cc9dbe53f0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about**) pick the cargo config file by existence and escape warning paths - ([ceca57d](https://github.com/rsvalerio/ops/commit/ceca57d777605e659a94dbebbc527f52266d1d8f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) return typed MatrixExpandError from the matrix API - ([b80a1b4](https://github.com/rsvalerio/ops/commit/b80a1b4a40179cc99c604d4dde46382242d3c76f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) restore the Stack re-export and $crate::Stack macro path - ([5055ca1](https://github.com/rsvalerio/ops/commit/5055ca17631f5566bbedd18e600f5c72206f1a7e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) stop doubling io errors in HasStagedFilesError and split the staged-files probe into helpers - ([03c92bc](https://github.com/rsvalerio/ops/commit/03c92bcd7c291c54e95f453e1f41887f765479db)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**about**) state end-state contracts instead of fix history in provider and identity comments - ([dfe6131](https://github.com/rsvalerio/ops/commit/dfe61317991b5324c20ca3f435d54722e4e04592)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) drop process-narration from clock and wave_create module docs - ([eef85e5](https://github.com/rsvalerio/ops/commit/eef85e505b7c52479df33096b9decfd5a08f6cdc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) describe --changed-only as a staged-files skip gate - ([6fd7266](https://github.com/rsvalerio/ops/commit/6fd72669266b400305d6f38e264b69a2f709268f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) summarize undocumented crate-local pub functions - ([25b1ad5](https://github.com/rsvalerio/ops/commit/25b1ad5a94d6cdf70839a8b2e615f788ae85c6e2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) strip scattered task provenance tags from command modules - ([d044cee](https://github.com/rsvalerio/ops/commit/d044ceece67e46b89eebe27c01fc2d56301f5ac9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) rewrite args and help docs as end state - ([a826dc1](https://github.com/rsvalerio/ops/commit/a826dc1a5840d56d665ff889a634017e07125c8d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) describe run_cmd family as end state, not task history - ([65500f3](https://github.com/rsvalerio/ops/commit/65500f3cac3e5a69b7b161259db7077b5b03adcd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) describe sec_cmd end state instead of task history - ([803798b](https://github.com/rsvalerio/ops/commit/803798b65ac78866014cf6ff3ca1c1d688c9fed3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) state the bounded-read and delegation behavior without rule IDs - ([aa387a8](https://github.com/rsvalerio/ops/commit/aa387a89aecf68d9b472349ef44c2305f00a9f19)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add missing doc summaries and strip task-tag provenance - ([e91412d](https://github.com/rsvalerio/ops/commit/e91412d3b82c051fcf22cdf6a88a77bfe70b641a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) describe the end state instead of citing review rule IDs - ([c344fcc](https://github.com/rsvalerio/ops/commit/c344fcca49cd443fc422636ef52942aa019fddc8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) drop task-id provenance from crate and test docs - ([9bb8d96](https://github.com/rsvalerio/ops/commit/9bb8d960ce090b0d90151bc05007619fc5e71e10)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) document DataRegistry::new and DataProviderError::not_found - ([78ab9bd](https://github.com/rsvalerio/ops/commit/78ab9bd6595d41838679ecb56c7d413f3093ad55)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) state the RemoteInfo field contract without provenance tags - ([cac19bc](https://github.com/rsvalerio/ops/commit/cac19bcbb14a2fd793265701e5e77085b316cc28)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) describe the end state, not the review journey - ([2302cdf](https://github.com/rsvalerio/ops/commit/2302cdface60cb7d8bd96767a6c09bcea01bb929)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) describe the end state, not the design journey - ([5f937b8](https://github.com/rsvalerio/ops/commit/5f937b8057caa975e395e62f8db37249f8a2d5be)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about**) document public struct fields and drop journey narration - ([1fb95c3](https://github.com/rsvalerio/ops/commit/1fb95c3420c5b87fbee5056b70e2ede872285694)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-go**) summarize undocumented pub items and strip task-history narration - ([4253963](https://github.com/rsvalerio/ops/commit/4253963253fd15645ccbd1e74dd41626309c162f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-node**) strip deferred-migration and design-choice narration - ([8575137](https://github.com/rsvalerio/ops/commit/8575137763482f61b892c5f3b895c412cf6c8825)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-terraform**) state end-state behavior and pin about-field ids independently - ([f986d10](https://github.com/rsvalerio/ops/commit/f986d10717cb86839fcfcc583e845067b59cb12c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-cargo-toml**) describe end state, not task history, in public docs - ([3ecae38](https://github.com/rsvalerio/ops/commit/3ecae38178c5c9401418daeb5cac2a058332769d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-cargo-update**) state dependency and test rationale without task journal - ([7071d6f](https://github.com/rsvalerio/ops/commit/7071d6fc1accfe3406ea3c35e6399ab03b3e3117)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-text-fixers**) document FixerOptions root and tracked_only - ([38acd55](https://github.com/rsvalerio/ops/commit/38acd55a837a651bad2bff02d8fb199ec36a32e8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-text-fixers**) state end-state guarantees, drop provenance tags - ([2dfd3fa](https://github.com/rsvalerio/ops/commit/2dfd3fa11df3a03bf8e4a027b3c01e672ce4d0be)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-loc**) describe behaviour instead of citing review rule IDs - ([4e8df9d](https://github.com/rsvalerio/ops/commit/4e8df9dbc9d9ed24394774ac4da6fbaaa0b1164c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) describe the end state in query and module docs - ([4ca806d](https://github.com/rsvalerio/ops/commit/4ca806d368044ee39d8e9c49bd8dd1c006053304)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) describe end state in crate docs, tests, and diagnostics - ([33c1bab](https://github.com/rsvalerio/ops/commit/33c1bab2c0911a263fd7717a647b3375ed18088b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) strip rule and task provenance tags from comments - ([dd0b3d9](https://github.com/rsvalerio/ops/commit/dd0b3d9112761ac882ef6c951a9333342ff29477)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) summarize public render, boxed-layout and config accessor methods - ([0281a2a](https://github.com/rsvalerio/ops/commit/0281a2ade43ba208d8e53ea15cd787718d02eb8c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) describe the views end state, not the migration - ([e95a568](https://github.com/rsvalerio/ops/commit/e95a5686378c045c6257696075c521f5e222ef17)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**metadata**) assert arg-list properties instead of the const's literal - ([b2fc740](https://github.com/rsvalerio/ops/commit/b2fc740b639244a837649ab7c036ae64d5b478d2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-go**) pin provider about-field ids instead of comparing base to itself - ([29e47fb](https://github.com/rsvalerio/ops/commit/29e47fb97dbf7d3052cfc3785188956a7bed782b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-go**) drop tautological provider-name assertion and document provider items - ([bc8d00b](https://github.com/rsvalerio/ops/commit/bc8d00b2122a939520010bdeb8600ae58344d553)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-python**) remove the tautological units_provider_name test - ([03836b9](https://github.com/rsvalerio/ops/commit/03836b9c2d53f9b459b2ab9a768cdb93c5333d5e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-commit**) iterate legacy markers in one install test and drop provenance tags - ([85f074e](https://github.com/rsvalerio/ops/commit/85f074e3da837f6461b6a30d43ece15606788718)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-push**) move public-API tests to tests/ - ([f95ff49](https://github.com/rsvalerio/ops/commit/f95ff49f0a4f428d1cb46247486756a3b3bf5596)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) pin the typed-payload downcast in normalise_pipeline_errors - ([4ea43b9](https://github.com/rsvalerio/ops/commit/4ea43b9f3458a963c33d4be96f382ed82edebba0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) assert the outcomes the best-effort tests name - ([084b20f](https://github.com/rsvalerio/ops/commit/084b20fb6fc37fb3607d452807c41b7afe2897bd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) assert collect error names the cargo spawn failure - ([d9bd080](https://github.com/rsvalerio/ops/commit/d9bd08074c2116f3ab221aa7e50525554764fa45)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) move public-API suite to tests/public_api - ([475787d](https://github.com/rsvalerio/ops/commit/475787dfb975fc6c30551833aeeb02966457f6d2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) pin every default exclusion behaviorally and state behavior in comments - ([4ed522a](https://github.com/rsvalerio/ops/commit/4ed522a88522cb9d71eeb2c175fce44656d68a24)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**create-review-tasks**) drop the unused chrono dependency - ([5fa55e9](https://github.com/rsvalerio/ops/commit/5fa55e9cb94b0b581e0fa7aae956970c2df5739b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**editions**) move 12 crates to edition 2024 with let-chain follow-ups - ([7aed966](https://github.com/rsvalerio/ops/commit/7aed966a84d744ff9169eca0fd619cf08542085d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**msrv**) declare the inherited rust-version in 4 more crates - ([58f84d5](https://github.com/rsvalerio/ops/commit/58f84d5336747a485f1e5b0a73f50d57d1532fd0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) import the tracing harness from ops_core::test_utils directly - ([952c793](https://github.com/rsvalerio/ops/commit/952c793f75738fb15d0fa9b2cfb5fa4d22389a22)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) model search output mode as OutputFormat instead of bools - ([08c339c](https://github.com/rsvalerio/ops/commit/08c339c44c8899653894bbfc565858fddd15c218)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) extract named phase helpers from overlong command functions - ([fee84fb](https://github.com/rsvalerio/ops/commit/fee84fbe46367e0e62c7a462f990b0cfafcbb8f3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) extract decode helpers and unify deny entry push arms - ([3b21484](https://github.com/rsvalerio/ops/commit/3b21484a63ec192d2be6ec66bd858c3ec4c690ba)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) drop dual-path ops_core Stack re-export - ([b7ece33](https://github.com/rsvalerio/ops/commit/b7ece33a09c24dfcb8fc632a4d338013afab367c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) forbid unsafe, keep one public path, state end-state docs - ([330636e](https://github.com/rsvalerio/ops/commit/330636eec889114f812bc10926c51af82fc4ea02)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) one public path per entry point and forbid unsafe_code - ([a95d796](https://github.com/rsvalerio/ops/commit/a95d79690112f94e19792bfbf91a21f4bb30b06e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about**) split overlong functions and read config layers without pre-probe - ([7be6d76](https://github.com/rsvalerio/ops/commit/7be6d763655d1c0837309679cef3d6c1dd0d9a55)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-java**) extract pom.rs opener, EOF-diagnostic and developers-scan helpers - ([da20baf](https://github.com/rsvalerio/ops/commit/da20bafa4224e744313bc968c5d5b447b2e6687d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-python**) extract pyproject field projection and document the extension type - ([75bf8dd](https://github.com/rsvalerio/ops/commit/75bf8dd8ccbd4ae300ba82ac7ca4b2ba35c412d5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-cargo-toml**) extract walk_ancestors canonicalization and deref string resolvers - ([7a1ed5b](https://github.com/rsvalerio/ops/commit/7a1ed5b233c969cc4c391eb74b3a566330246a50)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-cargo-update**) extract parse_update_output helpers and name the stderr-tail const - ([f667970](https://github.com/rsvalerio/ops/commit/f667970eb0dc2d933535e61c03aba5a23d27a231)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-text-fixers**) split run_fixer into per-file outcome helpers - ([9ca8710](https://github.com/rsvalerio/ops/commit/9ca87106817894755b67c2257f967feac0103ab8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-tfplan**) unify symlink-refusal errors and forbid unsafe code - ([cddd2d1](https://github.com/rsvalerio/ops/commit/cddd2d1ef5d29b70e9a64919c2502dade633eeea)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) split provide_via_ingestor and clear mutex poison on recovery - ([36f2111](https://github.com/rsvalerio/ops/commit/36f21110923f9cde446f1e590bac4636ad06f176)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) reuse the shared SQL identifier validator in the ingest path - ([f7d636e](https://github.com/rsvalerio/ops/commit/f7d636e93a8d60f27236c7055beaf8d76e79e290)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) extract soft-fail recovery and records loop from coverage parse - ([6b095e9](https://github.com/rsvalerio/ops/commit/6b095e998dadba5145a3e7af96fd3830d35e90a6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) split truncate_to_width truncation policies into helpers - ([6fb32ba](https://github.com/rsvalerio/ops/commit/6fb32ba553ca88977e3bb2d376adfcf6a083fbc5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) single public path for theme config types - ([b99590f](https://github.com/rsvalerio/ops/commit/b99590fb01ecce76379c87b7b9cc3256b6d4bb18)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) fold Skips::into_empty_scan into into_scan - ([25e6c5b](https://github.com/rsvalerio/ops/commit/25e6c5bf3eb3d681ddc4aa6a49cd621f26680ad1)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 54 - ([8506578](https://github.com/rsvalerio/ops/commit/850657872689f4f4cdf7528b145a52221ea80bba)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 70 - ([5c8d3cb](https://github.com/rsvalerio/ops/commit/5c8d3cbffb8752dddce0071abbbd5895e594d528)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 67 - ([7917e3a](https://github.com/rsvalerio/ops/commit/7917e3a85c066c35991f713a22c9003ec076cd81)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 66 - ([5e4a1a6](https://github.com/rsvalerio/ops/commit/5e4a1a60140a5141c9e43d7813628c0ade427a63)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 73 - ([be1c24a](https://github.com/rsvalerio/ops/commit/be1c24aca025d306c35736e01886ca2892a23fe4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 71 - ([4e3cb8f](https://github.com/rsvalerio/ops/commit/4e3cb8f94811aa9cd3cbcfd3a5c8624cfa5ffd7c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 69 - ([434b265](https://github.com/rsvalerio/ops/commit/434b26531252828f4937d2f9ef6d2aa0677991f0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 72 - ([ebff87c](https://github.com/rsvalerio/ops/commit/ebff87cfd34d5ba188cc52ecd70df2a29be54039)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 68 - ([e24afc8](https://github.com/rsvalerio/ops/commit/e24afc8cc6cee80d5ebc448cf40c685c844b6893)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 65 - ([0553215](https://github.com/rsvalerio/ops/commit/055321524fdb9f619b314e275930b142057fbc53)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 63 - ([043b90a](https://github.com/rsvalerio/ops/commit/043b90a12b98cfbcfbbf050b4a5f6bdf7398cb95)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 64 - ([bec7a5f](https://github.com/rsvalerio/ops/commit/bec7a5f811ceda2eb0159c21bbb52c653e882b1a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 61 - ([e5e7497](https://github.com/rsvalerio/ops/commit/e5e74976ffa50b5457a248eaecc4842d072807fb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 62 - ([0f7e989](https://github.com/rsvalerio/ops/commit/0f7e98911800326f03223b1dd6b2b6a082576d20)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 56 - ([6c8e28d](https://github.com/rsvalerio/ops/commit/6c8e28d912b2e49b66863ba35dce81a9bec57aef)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 59 - ([89524bf](https://github.com/rsvalerio/ops/commit/89524bf63729bb1f8541416d434a49cde56c8343)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 60 - ([393303c](https://github.com/rsvalerio/ops/commit/393303c2e4cd9c445a0e4e20bcae8925652f8fcf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 57 - ([c99accb](https://github.com/rsvalerio/ops/commit/c99accb3a34c74c03b7500be5975094d12d5a8b7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 55 - ([a32c0d8](https://github.com/rsvalerio/ops/commit/a32c0d86cb09329e8c259ba3d85786b8170730a4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 58 - ([88dea04](https://github.com/rsvalerio/ops/commit/88dea047e0eacd2fd0c7c21ba8e7ffc71c48f761)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage code-review waves 54-73 - ([0352900](https://github.com/rsvalerio/ops/commit/0352900933a673031ea3ee3d85ce55a81b55ea4a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.80.1](https://github.com/rsvalerio/ops/compare/fae44e6d30cc1dab66fb0d2ea7ac6076d55710af..v0.80.1) - 2026-10-10
#### 🐛 Bug Fixes
- (**about**) refuse root manifests that resolve outside the workspace - ([a5e37ca](https://github.com/rsvalerio/ops/commit/a5e37ca84e1c8583ec8263e1083a8e3c6e358588)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) fail id allocation and claim re-check on unreadable task directories (TASK-2435) - ([bfcc72a](https://github.com/rsvalerio/ops/commit/bfcc72aba3c7329bd09d85662ee70f6225bad805)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) error on unresolvable workspace members and add the unsafe_code floor - ([4aa1fc9](https://github.com/rsvalerio/ops/commit/4aa1fc97a029d5fe36c3d2df9968c52115fd8665)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) keep the IO error source in io_at and name the staged entry in read failures (TASK-2428) - ([b517bdb](https://github.com/rsvalerio/ops/commit/b517bdb2fa0b14522e98b7ef0028cc23c4bf0af4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) follow a symlinked ingest parent instead of refusing it - ([bfc32af](https://github.com/rsvalerio/ops/commit/bfc32af6a453cf1396028079239647c8ad8e4d80)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) compare ctime before the write-back rename and record the residual window - ([06c3df3](https://github.com/rsvalerio/ops/commit/06c3df37e138044e65fa7a512096e6c68b095d01)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**about**) remove task provenance tags from module docs - ([1d9bc64](https://github.com/rsvalerio/ops/commit/1d9bc644c5caadc0e6b1044c1208e4ebc7492466)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) present manifest and cache invariants as end state - ([32fe9ec](https://github.com/rsvalerio/ops/commit/32fe9ecf8620e514f94ab05243fed1cac4427261)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) drop change-history narration from error docs and tests - ([e4b3d14](https://github.com/rsvalerio/ops/commit/e4b3d14380c25b877a238afa8ae6f680885cf277)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sqlite**) describe connection hazards without narrating fixes - ([8378947](https://github.com/rsvalerio/ops/commit/837894716d3adc4700fc6fb723a482e6b935deac)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) strip task tags and history narration from docs and tests - ([e5b5443](https://github.com/rsvalerio/ops/commit/e5b5443f1b7ee9c8b9da67a3b9411a6b0c383ddf)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 51 - ([8eaaaca](https://github.com/rsvalerio/ops/commit/8eaaaca428dd0b7fd476a2bf9af3309180dbd9cb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 52 - ([6852a2a](https://github.com/rsvalerio/ops/commit/6852a2a9f52f82b17da039c92101e3e454d2b9f4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 53 - ([45f8caa](https://github.com/rsvalerio/ops/commit/45f8caa273003b12606fbf636b8228d854bef1de)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 50 - ([78f5c1e](https://github.com/rsvalerio/ops/commit/78f5c1e1ed2dcd0558713fdd631393276ea8d775)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) plan code-review waves 50-53 - ([fae44e6](https://github.com/rsvalerio/ops/commit/fae44e6d30cc1dab66fb0d2ea7ac6076d55710af)) - [@rsvalerio](https://github.com/rsvalerio)
- (**foundation**) drop the tracing dependency orphaned by the error propagation - ([1f64dd1](https://github.com/rsvalerio/ops/commit/1f64dd1d0ab3e83353dd8a06478ae2443d16a739)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.80.0](https://github.com/rsvalerio/ops/compare/109a27240ea6472fe7e41e8a51b2b1a882bc863e..v0.80.0) - 2026-10-10
#### 🚀 Features
- (**backlog**) collapse done waves to a total in wave list - ([2ff00fd](https://github.com/rsvalerio/ops/commit/2ff00fd4548a156eb3759665c4f72e4e9635019a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**backlog**) describe the done-wave collapse in wave list - ([4bda31e](https://github.com/rsvalerio/ops/commit/4bda31e5e62684f54dfc79aae54d25b1616f45b4)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**runner**) prove matrix overlap with an O_EXCL lock, not mkdir - ([109a272](https://github.com/rsvalerio/ops/commit/109a27240ea6472fe7e41e8a51b2b1a882bc863e)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.79.3](https://github.com/rsvalerio/ops/compare/a81dd14546eaaa57f68a9a3bf67e42169e3a98af..v0.79.3) - 2026-10-09
#### 🐛 Bug Fixes
- (**runner**) show a failed parallel step's real last output lines (TASK-2437) - ([a81dd14](https://github.com/rsvalerio/ops/commit/a81dd14546eaaa57f68a9a3bf67e42169e3a98af)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) file TASK-2437 - ([ba57e6d](https://github.com/rsvalerio/ops/commit/ba57e6ddfd2edef6740d5b0b8d80bded89f22ba1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- update backlogs tasks - ([4b733af](https://github.com/rsvalerio/ops/commit/4b733afc6083c0f29b648521ad7196f128da414e)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.79.2](https://github.com/rsvalerio/ops/compare/6f818ffed4c0fa194af4d6bddc25d04763459e82..v0.79.2) - 2026-10-09
#### 🐛 Bug Fixes
- (**about**) keep workspace members inside the root and never block on a FIFO manifest (TASK-2398, TASK-2399) - ([6154069](https://github.com/rsvalerio/ops/commit/61540697a3c616f499e53377216d9cfd40870c51)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**about-java**) ignore Gradle block comments and triple-quoted strings across lines (TASK-2365) - ([ed1ba7c](https://github.com/rsvalerio/ops/commit/ed1ba7c151f74a60b04e26edf6920d45aa963ce4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**about-java**) skip nested pom containers so their children never fill project fields (TASK-2364) - ([89d26bd](https://github.com/rsvalerio/ops/commit/89d26bd7f747e03e0a5361d32ba93931244bcc29)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**about-node**) name the failing field in package.json parse warnings and split parse_package_json (TASK-2360, TASK-2359) - ([4a91c44](https://github.com/rsvalerio/ops/commit/4a91c4421b59bdbbcae2a3ee376f3a588d339467)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**backlog**) surface unreadable task directories in scans and id allocation (TASK-2354) - ([6ff9d52](https://github.com/rsvalerio/ops/commit/6ff9d525ae21937d30096436096192d23fe23a25)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**cargo-toml**) ignore triple quotes in comments when finding [workspace] (TASK-2367) - ([c2ec14a](https://github.com/rsvalerio/ops/commit/c2ec14a4e352c9adedac9adb32516a96b269b1dc)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**core**) recover the global config path cache from a poisoned lock (TASK-2355, TASK-2356) - ([6b9c543](https://github.com/rsvalerio/ops/commit/6b9c543d19fd79fed1cb4995c7717e108efc14f9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**create-review-tasks**) label U+2028 and U+2029 as separators in payload rejections - ([6ab13d1](https://github.com/rsvalerio/ops/commit/6ab13d11183e6b687fbee521dd26794c26258917)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**create-review-tasks**) reject Unicode format characters in provider strings (TASK-2389, TASK-2390) - ([715944d](https://github.com/rsvalerio/ops/commit/715944d05985d493009ece0770c3966d893ba2eb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**deps**) decode cargo-deny's bitset exit codes (TASK-2349) - ([79f7de7](https://github.com/rsvalerio/ops/commit/79f7de7451c63d88f6050e8b3be0aa67b07c8c7f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**foundation**) report unparseable files and member manifests with line and column (TASK-2378, TASK-2379, TASK-2380) - ([b4bc346](https://github.com/rsvalerio/ops/commit/b4bc3461d3fb555dbd0b76bc340908412f26831a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**metadata**) list the real cargo metadata keys in the provider schema (TASK-2377) - ([cbf9f5c](https://github.com/rsvalerio/ops/commit/cbf9f5cac0d570ead17c9c6cdc779b7199f84582)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**sqlite**) leave the database directory's mode alone and name paths in IO errors (TASK-2412, TASK-2406, TASK-2407) - ([c0f47ad](https://github.com/rsvalerio/ops/commit/c0f47ad46a41f073e8eb1a0c7212551419917d09)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**sqlite**) accept any path character in bound-parameter paths (TASK-2411) - ([e45315f](https://github.com/rsvalerio/ops/commit/e45315fd472f2abfc328bd5896a765b5dad7b7c8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**test-coverage**) name a signal kill once in the llvm-cov exit error (TASK-2375) - ([8711bba](https://github.com/rsvalerio/ops/commit/8711bba0e0bc7dd14b6fd774074d2a3ecff3fba5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**text-fixers**) refuse write-back when the file changed or its directory became a symlink (TASK-2401) - ([a1813cc](https://github.com/rsvalerio/ops/commit/a1813cc7ed95e98da0ce56bcca80c1bd426620c7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**tokei**) report directories skipped at the depth cap and describe the end state in docs (TASK-2414, TASK-2415) - ([23b6365](https://github.com/rsvalerio/ops/commit/23b6365c62e8615a8679c8f1103a1999eec7bed9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
#### 📚 Documentation
- (**about**) point the typed manifest cache reference at its current file - ([9586f9d](https://github.com/rsvalerio/ops/commit/9586f9df59f70f3b509887dbdcbfd1b26389fa6e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**about**) describe current behaviour and document public items (TASK-2397, TASK-2400) - ([4252654](https://github.com/rsvalerio/ops/commit/42526540388abc98ef0ef6ecfaed9a0c89bab533)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**about-rust**) describe cache contracts as they are, not how they got here (TASK-2374) - ([8ca023b](https://github.com/rsvalerio/ops/commit/8ca023b6967d49296db92087e0aaaedaaacbeef6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**extension**) describe the current contract instead of change history (TASK-2352) - ([e1ce175](https://github.com/rsvalerio/ops/commit/e1ce175547015eed1a92693340103e14d8ba15fd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**hook-common**) drop the task-id reference from the git-dir probe comment - ([8ae273c](https://github.com/rsvalerio/ops/commit/8ae273c559979fe3c48f56347300bf0e2337f26e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**metadata**) describe current behaviour instead of migration history (TASK-2376) - ([7e907cb](https://github.com/rsvalerio/ops/commit/7e907cb1e7c2c356a9d5c48215bfa0b64fac40b7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**text-fixers**) document fix_eof and the crate-root public items (TASK-2402) - ([040ab7a](https://github.com/rsvalerio/ops/commit/040ab7a67f64c521f32aee3bcdad51f04f199321)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**tfplan**) document render_summary_table and render_outputs_table (TASK-2388) - ([405f02f](https://github.com/rsvalerio/ops/commit/405f02f519761b3be512722bc086854d023335bb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
#### 🧪 Testing
- (**loc**) document what each region holds and drop tautological tests (TASK-2382, TASK-2383) - ([185a156](https://github.com/rsvalerio/ops/commit/185a156c6f15440bf631805d3e8ccfe9682ff111)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
#### 🔧 Build System
- (**lints**) deny unsafe_code across the workspace (TASK-2368) - ([b10b808](https://github.com/rsvalerio/ops/commit/b10b8085d989b3689a0d820ef39834b031d91f51)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**run-before-commit**) drop the unused tracing dependency (TASK-2403) - ([61945bc](https://github.com/rsvalerio/ops/commit/61945bc504584a5bb78ff2caff4b7caf52a868c2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
#### 🚜 Refactoring
- (**about-rust**) extract glob entry resolution and log errors as fields (TASK-2372, TASK-2373) - ([6a5a1d6](https://github.com/rsvalerio/ops/commit/6a5a1d6f09cd0966109256f6f50dc3c428c658e6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**about-rust**) split find_duplicates into named helpers (TASK-2371) - ([6f818ff](https://github.com/rsvalerio/ops/commit/6f818ffed4c0fa194af4d6bddc25d04763459e82)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**about-terraform**) share the read_dir policy, split extract_required_version and describe the end state (TASK-2384, TASK-2385, TASK-2386, TASK-2387) - ([4131129](https://github.com/rsvalerio/ops/commit/41311296c260f8e2173896a895dd86b7925005c4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**backlog**) stage atomic writes through one helper (TASK-2353) - ([e2e3097](https://github.com/rsvalerio/ops/commit/e2e30979ab89698e8f97996ede013c6d476ecc1a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**cargo-update**) split parse_action_line by action (TASK-2366) - ([72b01cb](https://github.com/rsvalerio/ops/commit/72b01cbef0cb536f5229c7e56db33f0c653f5595)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**config-checkers**) split run_checker into named steps and state docs as current behaviour (TASK-2391, TASK-2392, TASK-2393) - ([fd79cb3](https://github.com/rsvalerio/ops/commit/fd79cb3b94104df6dd679470a18519db9959fd26)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**git**) share the capped .git read and describe current behaviour (TASK-2394, TASK-2395, TASK-2396) - ([01e0950](https://github.com/rsvalerio/ops/commit/01e095096e5690ee3a6aa09edf8692f79a7bc051)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**hook-common**) derive common traits on HookConfig and describe current behaviour in docs (TASK-2404, TASK-2405) - ([3d4c816](https://github.com/rsvalerio/ops/commit/3d4c81605882a28e3279edb6be9d150301218ec2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**loc**) split count_entry and map the streaming outcome in one helper (TASK-2381) - ([66abcf4](https://github.com/rsvalerio/ops/commit/66abcf4fedcd4b353caaed95e9dff71b281edfe9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**sqlite**) drop the unused get_source_checksum and document schema types (TASK-2413, TASK-2410) - ([f3e8584](https://github.com/rsvalerio/ops/commit/f3e8584a84f055a64f62db3b922c3080f7491a24)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**theme**) derive Debug on public theme types and describe the end state in docs (TASK-2361, TASK-2362) - ([c851164](https://github.com/rsvalerio/ops/commit/c8511641619d13f43117285a0ce4c082f6a85ea6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 49 - ([f5353db](https://github.com/rsvalerio/ops/commit/f5353dbeae347460696a8f8568be3718bf4969e4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 48 - ([0922840](https://github.com/rsvalerio/ops/commit/092284096f25ea8e3fe7a10cfb426be9b369e113)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 47 - ([0f05b39](https://github.com/rsvalerio/ops/commit/0f05b3982d0a67518e65005b70deb0b805579dc2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**backlog**) close code-review wave 46 - ([f7c3332](https://github.com/rsvalerio/ops/commit/f7c33328cad3cf02ff8ebfccdfc13c57674d369c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 41 - ([3edbec4](https://github.com/rsvalerio/ops/commit/3edbec409731adbbf6bbc941aab8a3095a4e3c68)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**backlog**) close code-review wave 45 - ([0236a1c](https://github.com/rsvalerio/ops/commit/0236a1c9b19908edf55c5ebe72224ba2ee944b0a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**backlog**) close code-review wave 42 - ([8dcb280](https://github.com/rsvalerio/ops/commit/8dcb280463ca2f19c6558aaee9f2823327355d45)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 44 - ([7377478](https://github.com/rsvalerio/ops/commit/7377478214ea53d45b7672c0ab56133c20525091)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**backlog**) close code-review wave 43 - ([ed35407](https://github.com/rsvalerio/ops/commit/ed35407a163495c968e9509234edb96b2b9d483e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5

- - -

## [v0.79.1](https://github.com/rsvalerio/ops/compare/a8c7d8d48f12114956e9b07fe7ad1cf7e973e524..v0.79.1) - 2026-10-04
#### 🐛 Bug Fixes
- (**foundation**) require a three-part version for the ops pin - ([33be55f](https://github.com/rsvalerio/ops/commit/33be55feb689059e2d3b36b78f4d34a637c92674)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**foundation**) compare the mise.toml ops pin as a floor (TASK-2350) - ([be2efc6](https://github.com/rsvalerio/ops/commit/be2efc6a62c811c93b097c8baabd006089ab4399)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2350 - ([58179c3](https://github.com/rsvalerio/ops/commit/58179c3f21bf75b596fcf9949a9ffafc292c22e1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5
- (**backlog**) file the foundation template's exact ops pin (TASK-2350) - ([a8c7d8d](https://github.com/rsvalerio/ops/commit/a8c7d8d48f12114956e9b07fe7ad1cf7e973e524)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- update backlogs tasks - ([bf2e1b9](https://github.com/rsvalerio/ops/commit/bf2e1b97647841a10ca8e89911422ab84ddd99ac)) - [@rsvalerio](https://github.com/rsvalerio)
- include extensions-java/about/target/ to gitignore - ([2623e64](https://github.com/rsvalerio/ops/commit/2623e64c32d7f0b030725af74391ef694c0b620b)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.79.0](https://github.com/rsvalerio/ops/compare/ac22c58da85192ea6ab5409283851519595bf38f..v0.79.0) - 2026-10-02
#### 🚀 Features
- (**init**) scaffold and drift-check mise.toml from the Rust foundation - ([4aecb02](https://github.com/rsvalerio/ops/commit/4aecb0230669db3e025723cd63021959fef8e9ae)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**deps**) decode cargo-deny license-not-encountered warnings - ([a176ac8](https://github.com/rsvalerio/ops/commit/a176ac8e438b75ac7f7014d4079806b73d54052b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🧪 Testing
- (**core**) keep directory opens out of Miri's atomic_write run - ([41021ab](https://github.com/rsvalerio/ops/commit/41021abf6c59f89ccd56640fe397707b8b9c9f84)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🔄 CI/CD
- call forge rust-ci at v1 now that v0.7.0 is released - ([7789052](https://github.com/rsvalerio/ops/commit/77890525280c69000756928949181998679aa8f3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- make `ops qa` the pre-push gate and run only it in CI - ([494e798](https://github.com/rsvalerio/ops/commit/494e798dbca47e2d66a776aa4c8bd6e165fb2e2e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- require rust-ci's verify and qa, drop the ops qa roll-up - ([4515508](https://github.com/rsvalerio/ops/commit/451550836703bb9397afc126d9339a6cec62f8f0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- install tools from mise.toml, as forge's rust-ci now does - ([ac22c58](https://github.com/rsvalerio/ops/commit/ac22c58da85192ea6ab5409283851519595bf38f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 39 - ([8c488fc](https://github.com/rsvalerio/ops/commit/8c488fc30488d61348dca2bd1e4b2ad2d55ae8d9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 40 - ([1887e4a](https://github.com/rsvalerio/ops/commit/1887e4aa9156c189ca020261a6c6d847e64e6129)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) park code-review wave 39 - ([bd2ea25](https://github.com/rsvalerio/ops/commit/bd2ea25d72fa386e8c2b494ad43edd381742940c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage waves 39 and 40, close TASK-2345 - ([b4052d7](https://github.com/rsvalerio/ops/commit/b4052d7793aa4e15a1c3dbc716657483e72c8bff)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) file ops deps license-not-encountered decoding bug - ([3b31a3c](https://github.com/rsvalerio/ops/commit/3b31a3c01125c80c302cf685ce329ad44b9837a2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) note rust-ci's renamed checks and dropped ops floor guard - ([07ffef1](https://github.com/rsvalerio/ops/commit/07ffef1e40081fb315676658bf3f45466520f4b4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) note forge rust-ci's move to the caller's mise.toml - ([0e98e84](https://github.com/rsvalerio/ops/commit/0e98e84019d7b2c0970e2cc33dfb18a636e0c3dc)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) file the rust-ci engine-input removal task - ([858075c](https://github.com/rsvalerio/ops/commit/858075c9871278d4f732997d656b761f05a3e6e5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) file the mise.toml foundation template follow-up from forge TASK-0050 - ([30b82ed](https://github.com/rsvalerio/ops/commit/30b82edff9123a3085e316a53e57d618ff110090)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close TASK-2345, done in #83 - ([f3bf9fa](https://github.com/rsvalerio/ops/commit/f3bf9fa3106909fa98e0d9eb31aeb6ca4a215e2e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) file ops deps license-not-encountered decoding bug - ([c704622](https://github.com/rsvalerio/ops/commit/c7046228d1bd96e2675b5deb0ca972295a30cbed)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) note rust-ci's renamed checks and dropped ops floor guard - ([f4bddf6](https://github.com/rsvalerio/ops/commit/f4bddf69abcac3d2da7eb555009947abd55fa470)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) note forge rust-ci's move to the caller's mise.toml - ([faec536](https://github.com/rsvalerio/ops/commit/faec536640369244a2f6fe5125635bb204db6069)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) file the rust-ci engine-input removal task - ([73997bb](https://github.com/rsvalerio/ops/commit/73997bb634a8604edc77a427b825066b27337f50)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) file the mise.toml foundation template follow-up from forge TASK-0050 - ([babfd04](https://github.com/rsvalerio/ops/commit/babfd042e99a9d8f33e8e718fd424ea6433b821d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.78.0](https://github.com/rsvalerio/ops/compare/1a6c9831c38b45d9d4ac7830bc385a450ff7781b..v0.78.0) - 2026-09-30
#### 🚀 Features
- (**lint-actions**) also lint composite action manifests - ([1a6c983](https://github.com/rsvalerio/ops/commit/1a6c9831c38b45d9d4ac7830bc385a450ff7781b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🔄 CI/CD
- drop the ops verify gate job - ([0958816](https://github.com/rsvalerio/ops/commit/0958816e0206462bb558f68dde3054e75dab67fe)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- restore the ops verify and ops qa required checks - ([68a381c](https://github.com/rsvalerio/ops/commit/68a381c4c41361be3c21837e3dc250a2bdad6bf8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- keep OPS__CARGO__LOCKED out of the workflow env - ([d8ec62d](https://github.com/rsvalerio/ops/commit/d8ec62d6e3182bfb3ceeafe55fbec46e192eee8a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- run the shared gates through forge's rust-ci - ([510b326](https://github.com/rsvalerio/ops/commit/510b3264d2ffda62976168adcfa9910ddba4ef99)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) link TASK-2328, 2329, 2339, 2343 to their PRs - ([06a206b](https://github.com/rsvalerio/ops/commit/06a206b917023577e05a2a93b5f78f4ae333c62b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) record progress on TASK-2328, 2329, 2339, 2343 - ([2325b6d](https://github.com/rsvalerio/ops/commit/2325b6d17a2c3ba5becf18e8efe3a83d79c9268e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- run lint-actions in run-before-commit - ([bdb46a2](https://github.com/rsvalerio/ops/commit/bdb46a2855abc59123ca18dac2e0accdf3e26937)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.77.0](https://github.com/rsvalerio/ops/compare/abc322c401db95633c72bfd41733764a162b486a..v0.77.0) - 2026-09-29
#### 🚀 Features
- (**runner**) register the text fixers' --check twins as builtins - ([abc322c](https://github.com/rsvalerio/ops/commit/abc322c401db95633c72bfd41733764a162b486a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**stack**) make verify check-only and add verify-fix - ([fe7e8e4](https://github.com/rsvalerio/ops/commit/fe7e8e443e8e644a1590668b2c827df7d0a6ad4c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- auto-fix on commit through verify-fix - ([11d4249](https://github.com/rsvalerio/ops/commit/11d424979c31367bb6a74556f7244c37b5d53ddb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.76.0](https://github.com/rsvalerio/ops/compare/138fa7c34884c00edcc26e2406259e0af42d372f..v0.76.0) - 2026-09-28
#### 🚀 Features
- (**explain**) opt-in --tool-versions reports installed tool versions - ([fa36ea6](https://github.com/rsvalerio/ops/commit/fa36ea6eac8f488359bcb17ea70b87a78bbdea20)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**runner**) write a JUnit XML report of step results with --junit <file> - ([b22727c](https://github.com/rsvalerio/ops/commit/b22727ccf574d51ca069818ec3cd79ec148f4d36)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**deps**) register deps via ExecCommandSpec::ops_subcommand - ([4435d6d](https://github.com/rsvalerio/ops/commit/4435d6d12ec282fb50f10b01b17f97e322018fd4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🔄 CI/CD
- run the gates through ops verify-check and ops qa-next - ([d6da4bf](https://github.com/rsvalerio/ops/commit/d6da4bf6d02c479d0adbcf7b74918b44ee7c9c8c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- move the lint-actions allow-list into .ops.toml - ([c318222](https://github.com/rsvalerio/ops/commit/c31822284ab50fccd739824002d99dc9a90e499a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 36 - ([08f3316](https://github.com/rsvalerio/ops/commit/08f331629a8abbc1b31e13cdbc95c0ff053744b8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 38 - ([91c053f](https://github.com/rsvalerio/ops/commit/91c053fcdc6b5916ce857301bb5fe251b38b8075)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 37 - ([36fb547](https://github.com/rsvalerio/ops/commit/36fb54782138c3c9399422942899662cbe308d74)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) triage waves 36-38 - ([138fa7c](https://github.com/rsvalerio/ops/commit/138fa7c34884c00edcc26e2406259e0af42d372f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.75.0](https://github.com/rsvalerio/ops/compare/35b939c635e4c2cf02a9d1145dde47d88a2ab27f..v0.75.0) - 2026-09-28
#### 🚀 Features
- (**cli**) add msrv and lint-actions built-ins - ([fceb23f](https://github.com/rsvalerio/ops/commit/fceb23f232d44ed44e75c455edd77a9ddd3f53b7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**config**) add [cargo] locked switch to run cargo commands with --locked - ([f0151bc](https://github.com/rsvalerio/ops/commit/f0151bc6daf523ef3e4e1d7b80d52fb74f311803)) - [@rsvalerio](https://github.com/rsvalerio)
- (**explain**) report rustup as the tool ops msrv needs - ([c886bf1](https://github.com/rsvalerio/ops/commit/c886bf1db87774187467ac66a5260bbc0fc9e110)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**explain**) list the external tools a plan needs in ops explain --json - ([c717a6c](https://github.com/rsvalerio/ops/commit/c717a6cbc83d76acba51c53b3506095915fa2d9e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**runner**) emit GitHub Actions groups, annotations and a step summary in CI - ([2924842](https://github.com/rsvalerio/ops/commit/2924842c54d1cf4d315213d28e3bafb2b5aeb30b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- add CI-safe check modes (verify-check, fmt-check, tw/eof --check, deps --check) - ([8cf3ad2](https://github.com/rsvalerio/ops/commit/8cf3ad2dddbce3107b49b43913ce737f4e7fb4ae)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**config**) apply [cargo] locked to cargo +toolchain commands - ([78680b8](https://github.com/rsvalerio/ops/commit/78680b8866fc059df692a5c5868d44d687ec177d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 📚 Documentation
- separate the lint-actions exemptions in the commands table - ([18c8e40](https://github.com/rsvalerio/ops/commit/18c8e404f42ee0fb2b63c9464193ee44428e2fe5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- document verify-check, check flags and [cargo] locked - ([615fbb0](https://github.com/rsvalerio/ops/commit/615fbb018297ed3cd1068d220d14701947880c1e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- fail the fmt job on unformatted code - ([d0b79ab](https://github.com/rsvalerio/ops/commit/d0b79abe3ed57c82f505633a51d63b1360a99555)) - [@rsvalerio](https://github.com/rsvalerio)
- run the MSRV and workflow guards through ops built-ins - ([01237b7](https://github.com/rsvalerio/ops/commit/01237b740154fac4343223221b754524dc8fe771)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) file event0 --locked follow-up from wave 32 - ([ecd6f7e](https://github.com/rsvalerio/ops/commit/ecd6f7ee3cfc926f5791566f2ae3a739b2e9f65c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 32 - ([2e3657d](https://github.com/rsvalerio/ops/commit/2e3657dcc89eaef5833b465ec9fd530f6c12241e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 33 - ([ebf6b8f](https://github.com/rsvalerio/ops/commit/ebf6b8f280101af07ca77776da4db032cca966e7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) record code-review wave 35 progress - ([70cf40a](https://github.com/rsvalerio/ops/commit/70cf40a63ee049f853c7a2faf23d7a6d22b3e397)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 34 - ([7745872](https://github.com/rsvalerio/ops/commit/7745872b78a70bd4be3ffe4c3ac6a83800291cff)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) triage ops-alignment tasks into waves 32-35 - ([35b939c](https://github.com/rsvalerio/ops/commit/35b939c635e4c2cf02a9d1145dde47d88a2ab27f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.74.0](https://github.com/rsvalerio/ops/compare/6c2ffbe81c276993cabd9c5f0864a9e74ea2a61f..v0.74.0) - 2026-09-28
#### 🚀 Features
- (**init**) scaffold and drift-check the Rust foundation with ops init --rust - ([ac1a8e4](https://github.com/rsvalerio/ops/commit/ac1a8e4dc21c18b653172110dee51d59082025ef)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) record TASK-2330 progress - ([3454dbf](https://github.com/rsvalerio/ops/commit/3454dbf68e71a20d81c3f113815eee09b6476c60)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) file ops-alignment tasks TASK-2322..2330 - ([f58dc8b](https://github.com/rsvalerio/ops/commit/f58dc8bbca81c4a72d415a77adfb8b69827fc0e2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- align ops's clippy, deny and nextest config with the Rust foundation - ([5795a7c](https://github.com/rsvalerio/ops/commit/5795a7cfebd3149041e62d50759c01d8b009c7dd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- update backlogs tasks - ([6c2ffbe](https://github.com/rsvalerio/ops/commit/6c2ffbe81c276993cabd9c5f0864a9e74ea2a61f)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.73.0](https://github.com/rsvalerio/ops/compare/90ffd4cdbbaf08b9f995ad65b28b85d78eedda4d..v0.73.0) - 2026-09-28
#### 🚀 Features
- (**deps**) report unused dependencies via cargo-machete - ([90ffd4c](https://github.com/rsvalerio/ops/commit/90ffd4cdbbaf08b9f995ad65b28b85d78eedda4d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 📚 Documentation
- (**deps**) describe the unused-dependencies check - ([c43c965](https://github.com/rsvalerio/ops/commit/c43c965ac1169775ae49e5de0dfcbc79e4000dcd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) add TASK-2321 - ([21c1190](https://github.com/rsvalerio/ops/commit/21c1190920c4c74a565ef4bf90b8600eaaf1fc47)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.72.0](https://github.com/rsvalerio/ops/compare/f24747592b33a708a999fa2d5be97204322b0a14..v0.72.0) - 2026-09-27
#### 🚀 Features
- (**about**) report per-profile incremental in about machine - ([b48dd38](https://github.com/rsvalerio/ops/commit/b48dd3838052a52a1439605215ac5e3e6aa482b5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**cli**) make clippy-findings schema v2 the default - ([f405569](https://github.com/rsvalerio/ops/commit/f40556971e300da51ba0d1907e0379abf78621ba)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**about**) follow cargo config includes in about machine - ([5a566b0](https://github.com/rsvalerio/ops/commit/5a566b04a97088d6d04ae6c313e7338ded15ffa9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**about**) prefer .cargo/config over config.toml like cargo does - ([525f7e8](https://github.com/rsvalerio/ops/commit/525f7e838c4e0278d5eb1ce8e33e831d9e383699)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**about**) gate build-dependency and proc-macro edges on the host - ([02fd21c](https://github.com/rsvalerio/ops/commit/02fd21ced9bccb112f9d8ff3009a4ef0f1be12e5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🧪 Testing
- (**tfplan**) write terraform stubs out of process to avoid ETXTBSY - ([f247475](https://github.com/rsvalerio/ops/commit/f24747592b33a708a999fa2d5be97204322b0a14)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2317 - ([818bf82](https://github.com/rsvalerio/ops/commit/818bf82d1231ac608de6e209f68ff18b2a2ce3ba)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close TASK-2320 - ([38a7080](https://github.com/rsvalerio/ops/commit/38a7080b67e424dbb8efc6a316ace2833fcf98ef)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close TASK-2319 - ([9ada8d8](https://github.com/rsvalerio/ops/commit/9ada8d8033e36020878aec37c9982c065ad85742)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close TASK-2318 - ([2fb8bf4](https://github.com/rsvalerio/ops/commit/2fb8bf41629d7d370dac15bbce7e685b5df7b0e3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.71.0](https://github.com/rsvalerio/ops/compare/3fe9ed7157ea8a61af6299495e21e91378c40416..v0.71.0) - 2026-09-27
#### 🚀 Features
- (**about**) report cargo incremental setting in about machine - ([54e41ba](https://github.com/rsvalerio/ops/commit/54e41ba21a23cb968c3547213b18bd38342173f3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**about**) filter --duplicates by target platform - ([39d4f2a](https://github.com/rsvalerio/ops/commit/39d4f2aa8eb702a2ccc32efa939c083082fbc54b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**extension**) let callers hand providers request arguments - ([14c2473](https://github.com/rsvalerio/ops/commit/14c2473c156978afbe645faed1f041f6bdb3e26b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**cli**) keep clippy-findings schema v1 as the default wire format - ([d738a0a](https://github.com/rsvalerio/ops/commit/d738a0a49fb139aca012259a3e4cd74cb9b813f3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) emit camelCase keys in the clippy-findings report - ([b0e7536](https://github.com/rsvalerio/ops/commit/b0e7536fc34bdde20dafd8b365960503724b980f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🔧 Build System
- (**deps**) update comfy-table to 7.2.2 to drop duplicate crates - ([bccd672](https://github.com/rsvalerio/ops/commit/bccd672506b463ebc53d2fbf4ee6d25c2504373d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) retarget TASK-2317 to the v2 default flip - ([c564d7d](https://github.com/rsvalerio/ops/commit/c564d7d8798dff3e817bf13c52f6e7f4f9bd884e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 29 - ([49ef3d7](https://github.com/rsvalerio/ops/commit/49ef3d7899a67303fa5d69dd7c58b7f53da459e1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 30 - ([58db4af](https://github.com/rsvalerio/ops/commit/58db4aff887ffaff23357c704a3f5dae980534b3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 31 - ([8a278c0](https://github.com/rsvalerio/ops/commit/8a278c0da54f249f22ab74fc44c814c2f8717ea0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) triage waves 29-31 - ([5fa0e50](https://github.com/rsvalerio/ops/commit/5fa0e503345c8c3b1d377f8f9c9e897de3028c22)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- update backlogs tasks - ([3fe9ed7](https://github.com/rsvalerio/ops/commit/3fe9ed7157ea8a61af6299495e21e91378c40416)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.70.0](https://github.com/rsvalerio/ops/compare/30bc1ada1d3866aeb869916ecd24b9d5644fbe0a..v0.70.0) - 2026-09-27
#### 🚀 Features
- (**cli**) run clippy-findings under --locked and allow feature selection - ([a91b69b](https://github.com/rsvalerio/ops/commit/a91b69b5adc4de3334552a40e206fb526af20f76)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2309 - ([27059ac](https://github.com/rsvalerio/ops/commit/27059acd5a3f294188eec15829c5372376d44f84)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close TASK-2302 after the first live apt publish - ([30bc1ad](https://github.com/rsvalerio/ops/commit/30bc1ada1d3866aeb869916ecd24b9d5644fbe0a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.69.0](https://github.com/rsvalerio/ops/compare/4c6798f8e3d31d64068a2e84e1398cd99317b522..v0.69.0) - 2026-09-27
#### 🚀 Features
- add contributing guide, security policy and code of conduct - ([0b0d652](https://github.com/rsvalerio/ops/commit/0b0d652feb16c6a1580657832e6cecaafa0f5964)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 📚 Documentation
- (**agents**) adopt the agents.md section layout - ([d53948f](https://github.com/rsvalerio/ops/commit/d53948fbd068335cbb6b1fb6c8d655b37e874d83)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**readme**) follow the standard-readme spec and move reference material to docs/ - ([39615ec](https://github.com/rsvalerio/ops/commit/39615ec364245e1dcf6cbebde712e002f7af4d2c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**readme**) install curl and gpg before adding the apt key - ([fed4e96](https://github.com/rsvalerio/ops/commit/fed4e96ec1a9a9dbbd7670d08c4f759d218a80da)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**readme**) document apt installation - ([fbc609b](https://github.com/rsvalerio/ops/commit/fbc609b41f133ffa8720f42afa553f19b079089e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- fix the README usage fences and the Rust qa composites in command-mappings - ([cc9a9ab](https://github.com/rsvalerio/ops/commit/cc9a9ab9486a842fcc33cc69a822357af4662a81)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- point code comments at the docs pages that now hold the README reference - ([aba31b6](https://github.com/rsvalerio/ops/commit/aba31b6a8477258bc20425e785ebb90201d01027)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🔄 CI/CD
- (**release**) publish .debs to rsvalerio/apt for real (drop dry-run) - ([4c6798f](https://github.com/rsvalerio/ops/commit/4c6798f8e3d31d64068a2e84e1398cd99317b522)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) record TASK-2302 release gap and container install check - ([31eda76](https://github.com/rsvalerio/ops/commit/31eda7608d2a7ca304d653377e0ea16f84fdcffa)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close TASK-2277 after dbsec adopted the matrix doc-default - ([968b501](https://github.com/rsvalerio/ops/commit/968b501a576628cd3c68821653d5eef8716a8c08)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) record TASK-2302 dry-run results - ([a9be77e](https://github.com/rsvalerio/ops/commit/a9be77e0d281e51836df8f2de8850bd4f787433a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.68.0](https://github.com/rsvalerio/ops/compare/09d646c34dd14c923122239394e3b422dbaa0d9a..v0.68.0) - 2026-09-26
#### 🚀 Features
- (**about**) merge rustflags arrays across cargo config layers - ([746c084](https://github.com/rsvalerio/ops/commit/746c0848862a868cdbbe41e1722f1331b9501c08)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) warn when a config command is shadowed by a builtin - ([2c1b90a](https://github.com/rsvalerio/ops/commit/2c1b90ae14d156944d7889c7542389ee019b263a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**about**) report no rustflags when cargo rejects a string/array merge - ([00ef11d](https://github.com/rsvalerio/ops/commit/00ef11dea1bec05d7856458ddde37a9e5cdfd337)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) keep the shadowed-command warning out of --raw output - ([1b68acc](https://github.com/rsvalerio/ops/commit/1b68acc232e7feb9570f99d5ec14ca3bce0bbaca)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 📚 Documentation
- (**readme**) document apt installation - ([5f2359d](https://github.com/rsvalerio/ops/commit/5f2359d73ef486c9a56c5364da5913d69536d549)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🔄 CI/CD
- (**release**) least-privilege deb publish permissions; defer apt README until live - ([d95a078](https://github.com/rsvalerio/ops/commit/d95a078b878e2527ccb74087e24aed19578719d2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**release**) publish .debs to rsvalerio/apt via forge publish-deb-dist (dry-run) - ([13c5673](https://github.com/rsvalerio/ops/commit/13c5673c500d779799806d303b7d8d92b115749a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) record PR #71 review outcomes - ([1bcbabd](https://github.com/rsvalerio/ops/commit/1bcbabd7b4e59a39aa841496d7e350cd7da40d09)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close TASK-2308 and TASK-2306, progress TASK-2302 - ([30caab4](https://github.com/rsvalerio/ops/commit/30caab410b9f7c3023a4477b97bcddc0a8b6f433)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- update backlogs tasks - ([09d646c](https://github.com/rsvalerio/ops/commit/09d646c34dd14c923122239394e3b422dbaa0d9a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.67.0](https://github.com/rsvalerio/ops/compare/433f3ba5af21bb3c067969bcaa302d7c4e1dfb0a..v0.67.0) - 2026-09-26
#### 🚀 Features
- (**about**) evaluate cfg target tables and anchor target dir at workspace root - ([82e4880](https://github.com/rsvalerio/ops/commit/82e4880475a6162f600f7f2911da36a5944caf53)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**about**) add --include-dev to ops about dependencies --duplicates - ([5d0ec0c](https://github.com/rsvalerio/ops/commit/5d0ec0c80193b01c515e5890d6eb68d0ca6b8b98)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**about**) list build targets in ops about crates --json - ([1996df1](https://github.com/rsvalerio/ops/commit/1996df197aa2e3c8b24278c211944e23c176dc38)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) add wave create --members to create and link a wave in one step - ([d3028c9](https://github.com/rsvalerio/ops/commit/d3028c918cd5a47a03f1267337c4548b6da74271)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**cargo-update**) accept cargo's (available: vX) annotation without warning - ([e8d7eaa](https://github.com/rsvalerio/ops/commit/e8d7eaaafeb3cdd5660723a3719567209b8a384e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) refuse global --dry-run for builtins that cannot preview - ([8145377](https://github.com/rsvalerio/ops/commit/814537713c5182e93c23fa0991a97504a06a895d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**terraform**) rename the init default to tf-init so ops init cannot shadow it - ([d852714](https://github.com/rsvalerio/ops/commit/d852714c63d3514f0f86946542387032ed56b166)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🔄 CI/CD
- (**backlog**) compile and test the non-Unix allocation lock on Windows - ([b40cce3](https://github.com/rsvalerio/ops/commit/b40cce3011a8de76ac195dba032272b0a330ed88)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 27 - ([b2a8e99](https://github.com/rsvalerio/ops/commit/b2a8e99246bd80b74ccd39872e80731ae0eb36b5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 28 - ([4da9521](https://github.com/rsvalerio/ops/commit/4da95216dbc4dc4bb443aae045c017f03a128145)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 26 - ([d5f717c](https://github.com/rsvalerio/ops/commit/d5f717c0c9c7b227a1327f2a12784baebfe0c435)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) triage waves 26-28 and move TASK-2295 to rsvalerio/ai - ([433f3ba](https://github.com/rsvalerio/ops/commit/433f3ba5af21bb3c067969bcaa302d7c4e1dfb0a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.66.0](https://github.com/rsvalerio/ops/compare/706b9f6e3e7b93795984d4e83ea893c14cf80c8d..v0.66.0) - 2026-09-26
#### 🚀 Features
- (**about**) add --json to about crates/loc/dependencies and backlog search, about machine, dependencies --duplicates - ([fd07f2e](https://github.com/rsvalerio/ops/commit/fd07f2e161b39ee44f988ed884b7d661476a041f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) add commit, wave overlap and wave claim/park handlers - ([8c6f5d6](https://github.com/rsvalerio/ops/commit/8c6f5d68327ee1dc151b56ed1bc0cae6789e8e4c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) idempotent task create keyed on --unless-exists under an allocation lock - ([b1590f1](https://github.com/rsvalerio/ops/commit/b1590f1c62f939cbe660d3b99e2348b99eb02cd3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) add ops explain, a read-only resolved plan with --json - ([c67ce90](https://github.com/rsvalerio/ops/commit/c67ce909f8b7c3395f92d69631db2456a0352fb6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) add ops lock and wire backlog commit, wave overlap/claim/park - ([696fd61](https://github.com/rsvalerio/ops/commit/696fd6174e6d8cb62c7e97901cb26499e1592cc3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) add ops clippy-findings survey and expose backlog create --unless-exists - ([ba4bc42](https://github.com/rsvalerio/ops/commit/ba4bc42bf43675dadb9449437f6aad038b0313c9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**core,runner**) record clone/extend provenance and expose command store lookup - ([d9dce8e](https://github.com/rsvalerio/ops/commit/d9dce8eee82c426d6ed25a2a04da3ed072fb943e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**sqlite**) add query_rust_loc_files for per-crate Rust LOC splits - ([0c8ff54](https://github.com/rsvalerio/ops/commit/0c8ff54c6d58ad53a36971cb91bd36f8663915db)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**about**) probe the sccache on PATH, not the configured wrapper - ([2b8469d](https://github.com/rsvalerio/ops/commit/2b8469d9a854bb222463378754b4c8f97839a2e2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) commit a renamed or moved task's old-path deletion - ([7a8551d](https://github.com/rsvalerio/ops/commit/7a8551dda88c25c5f013e2021ccca0c48f13c1b4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) never execute under --dry-run for hook runners and backlog writes - ([f568e11](https://github.com/rsvalerio/ops/commit/f568e119f6bce81150c7fbd24b5d8ecb44d861fd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 📚 Documentation
- list every backlog action that refuses --dry-run - ([7aa40fb](https://github.com/rsvalerio/ops/commit/7aa40fb85f2fd61bd02bcfdacffb6e8c24cb1866)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- document about --json, about machine and dependencies --duplicates - ([04ab0e6](https://github.com/rsvalerio/ops/commit/04ab0e68d684434235e982612e85edb7dd6af9f0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- document ops lock, backlog commit and wave overlap/claim/park - ([0d67c1f](https://github.com/rsvalerio/ops/commit/0d67c1f587823e18063b8e07ad4eb02ebcc01668)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🚜 Refactoring
- (**cli**) pass the hook runners the shared config by reference - ([47e9d84](https://github.com/rsvalerio/ops/commit/47e9d84b5f715e1f6622c5d78a3ab1e6bee151b8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 24 - ([95169b7](https://github.com/rsvalerio/ops/commit/95169b7b14336f38818933473584ffcc8a3bcff1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 22 - ([8f954d3](https://github.com/rsvalerio/ops/commit/8f954d3c31eb8d22e12cf06b6d8e247599f6510b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 23 - ([0b3cae2](https://github.com/rsvalerio/ops/commit/0b3cae26da8a9cfb8edf91be12d805eeac3a28e7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**backlog**) close code-review wave 25 - ([3a7e42a](https://github.com/rsvalerio/ops/commit/3a7e42abbc133b0df71ac1c5af4d6eb7000c4e06)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- update backlogs tasks - ([5545cf3](https://github.com/rsvalerio/ops/commit/5545cf3f9de3bab3983d4915adb20a25ffd9b052)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlogs tasks - ([a6b1e99](https://github.com/rsvalerio/ops/commit/a6b1e99b4e8a2ada2d0df143abb0b71169e00d60)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlogs tasks - ([706b9f6](https://github.com/rsvalerio/ops/commit/706b9f6e3e7b93795984d4e83ea893c14cf80c8d)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.65.0](https://github.com/rsvalerio/ops/compare/5c91614593903b0031582bfce9da20ed80be8dfd..v0.65.0) - 2026-09-26
#### 🚀 Features
- (**cli**) render one row per matrix cell and list cells in --dry-run - ([81e67ba](https://github.com/rsvalerio/ops/commit/81e67ba29d01bf7f0d35d75a3f8fec6f6c8b0e7c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**config**) add strategy.matrix to exec commands - ([5c91614](https://github.com/rsvalerio/ops/commit/5c91614593903b0031582bfce9da20ed80be8dfd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**runner**) run a matrix command's cells as a single plan step - ([5698fe3](https://github.com/rsvalerio/ops/commit/5698fe3eed07bc10e14f4f2f7f4dbde6593379fb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**config**) expand matrix axes in name order regardless of map order - ([f824dd4](https://github.com/rsvalerio/ops/commit/f824dd4bb96118d66319e0c3907d45bda49d7c80)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**runner**) count matrix cells against the batch's OPS_MAX_PARALLEL cap - ([a57c277](https://github.com/rsvalerio/ops/commit/a57c277d4bd5b5bd2d0baf3c9e79f1a837a12b41)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 📚 Documentation
- (**readme**) document strategy.matrix with the doc-default example - ([d770e6e](https://github.com/rsvalerio/ops/commit/d770e6ef16e0b8c2e4e3ca49c531b17b2319da66)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) add TASK-2277 strategy.matrix - ([4d7c624](https://github.com/rsvalerio/ops/commit/4d7c624512fcd1b848e13592e99a3a9f5a616255)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.64.0](https://github.com/rsvalerio/ops/compare/0a165623c590c88f196209d068ca83fb8ce48e13..v0.64.0) - 2026-09-26
#### 🚀 Features
- (**sec**) honour .trivyignore.yaml, include dev deps, report out-of-scope IaC files - ([0a16562](https://github.com/rsvalerio/ops/commit/0a165623c590c88f196209d068ca83fb8ce48e13)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 🐛 Bug Fixes
- (**sec**) walk ancestor ops projects when listing out-of-scope IaC files - ([87acd10](https://github.com/rsvalerio/ops/commit/87acd1053b8cb4d1849980cdfd86828a5d631959)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) complete TASK-2276 - ([45ac909](https://github.com/rsvalerio/ops/commit/45ac9093a1c9d893c27fba5982865aad9fba545e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)

- - -

## [v0.63.0](https://github.com/rsvalerio/ops/compare/4ae506b2594f0dbf08b5bd8828e07b435073df20..v0.63.0) - 2026-09-26
#### 🚀 Features
- (**tfplan**) describe plan changes by target, resource and changed attributes - ([c265403](https://github.com/rsvalerio/ops/commit/c265403305a06d50b43d7764aecc8a13f8317d9b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
#### 📚 Documentation
- update README for the backlog create-review-tasks path - ([87ffb27](https://github.com/rsvalerio/ops/commit/87ffb270d6aa633ae21bcd2eaf8e2ee9140bd769)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🧪 Testing
- (**cli**) canonicalize backlog test tempdir roots - ([3415d51](https://github.com/rsvalerio/ops/commit/3415d51bce884e3ae19a97af8d8d029ce7d69619)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5.5 (1M context)
- (**cli**) pin global --dry-run propagation into backlog local flags - ([96d9445](https://github.com/rsvalerio/ops/commit/96d9445eb4a2ca2f8e922a44c346e82634e12c58)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🚜 Refactoring
- (**cli**) move create-review-tasks under ops backlog - ([4ae506b](https://github.com/rsvalerio/ops/commit/4ae506b2594f0dbf08b5bd8828e07b435073df20)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- update backlog tasks - ([62db80f](https://github.com/rsvalerio/ops/commit/62db80f534d994c0dd2a8777f1ddf68e55889596)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.62.0](https://github.com/rsvalerio/ops/compare/7b0689fa3aeb0bd9074f854bc3bab9bc7bc43791..v0.62.0) - 2026-09-20
#### 🚀 Features
- (**core**) let [extend.<name>] override help and auto-extend it for appended commands - ([ba0e39c](https://github.com/rsvalerio/ops/commit/ba0e39cf8c40f08b4fdceb1b92db11ecb97df0be)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**runner**) run each nested group under its own schedule via plan trees - ([7b0689f](https://github.com/rsvalerio/ops/commit/7b0689fa3aeb0bd9074f854bc3bab9bc7bc43791)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🐛 Bug Fixes
- (**core**) name command-only layers' appends in an existing extend help override - ([a335c63](https://github.com/rsvalerio/ops/commit/a335c63fc2eff7b6b18cd819c14a7a4140a9d247)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 📚 Documentation
- update group-scheduling and extend rules in the README - ([180aeae](https://github.com/rsvalerio/ops/commit/180aeaebd278944831e083bd81b6d4cfe14eb8c8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2274 and TASK-2275 - ([0e71122](https://github.com/rsvalerio/ops/commit/0e7112282019c42a9c05e256c61e08a1b944b5e8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code

- - -

## [v0.61.0](https://github.com/rsvalerio/ops/compare/22e50683b7467beaf9c85002c955e9141e6d74ca..v0.61.0) - 2026-09-19
#### 🚀 Features
- (**backlog**) render and write the five-key backlog.config.yml subset - ([29ed2ac](https://github.com/rsvalerio/ops/commit/29ed2acb35c13290119809293c5ff202882db489)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**cli**) add ops backlog init with .ops.toml-first config precedence - ([3c09834](https://github.com/rsvalerio/ops/commit/3c0983458faa8c4e15bf2628d9c21f5b082e87ce)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**core**) add [backlog] config section to .ops.toml - ([d675f40](https://github.com/rsvalerio/ops/commit/d675f40218e16434aeba0a866dcf7db220478a7a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🐛 Bug Fixes
- (**backlog**) address review findings on PR #62 - ([4072bd8](https://github.com/rsvalerio/ops/commit/4072bd8109fd48b2c92dd53e024421cfc12775ac)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 📚 Documentation
- (**backlog**) document ops backlog init and the two config sources - ([25b57f0](https://github.com/rsvalerio/ops/commit/25b57f0b40b521319f2670cc15264a59372d9df0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**readme**) adopt a-good-readme-template structure - ([677778f](https://github.com/rsvalerio/ops/commit/677778f7a47c6544e83c49d0bbf9c10b1460af09)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- sync AGENTS.md, README.md, and components.md with the code - ([22e5068](https://github.com/rsvalerio/ops/commit/22e50683b7467beaf9c85002c955e9141e6d74ca)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- (**backlog**) file TASK-2274 extend help and TASK-2275 nested group scheduling - ([29821b1](https://github.com/rsvalerio/ops/commit/29821b145fcdcb4e294a9cb680ca5e7fc4fd4191)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)

- - -

## [v0.60.0](https://github.com/rsvalerio/ops/compare/0d733fa33bc1c36cac2a4a25fd5d469c7d9e6aff..v0.60.0) - 2026-09-18
#### 🚀 Features
- (**config**) append exec args via [extend] and clone commands - ([7da876c](https://github.com/rsvalerio/ops/commit/7da876c47c6f40deb1ffe0380b60b73459bf3651)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🐛 Bug Fixes
- (**config**) never inherit the source's aliases in a clone - ([4f0525f](https://github.com/rsvalerio/ops/commit/4f0525fce0856c90e2989d9f5a02910d72020691)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🔄 CI/CD
- fail skip surfacing when the JUnit report is missing - ([4c7c304](https://github.com/rsvalerio/ops/commit/4c7c304112d6bebcdfa195053709493695aaefaf)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- surface skip_precondition lines from the nextest ci profile - ([1addfee](https://github.com/rsvalerio/ops/commit/1addfeecc4a2038af12fd46594841e4f140fa0f7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🚜 Refactoring
- (**about**) decompose scan_line into named stages - ([5cc7b2a](https://github.com/rsvalerio/ops/commit/5cc7b2ab43d618b7055747e18c5a92a86c27cf84)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- update backlogs tasks - ([0d733fa](https://github.com/rsvalerio/ops/commit/0d733fa33bc1c36cac2a4a25fd5d469c7d9e6aff)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.59.0](https://github.com/rsvalerio/ops/compare/02aa032121966eded956b43dca4b131ee19884a1..v0.59.0) - 2026-09-18
#### 🚀 Features
- (**sec**) skip build and dependency directories by default (TASK-2264) - ([0ed53b2](https://github.com/rsvalerio/ops/commit/0ed53b21b2cb4b3ce046c6fbee1356a286df9045)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about**) spawn the absolute ops binary for the about command - ([b9124a9](https://github.com/rsvalerio/ops/commit/b9124a9e7ac5e07fcb9c01204e79c4f9f4ba3513)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) pin in-flight coverage slots against LRU eviction - ([913c039](https://github.com/rsvalerio/ops/commit/913c0391a649c365ab33846401eb0bfed40e21c9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**cli**) run each named command as its own plan (TASK-2262) - ([4bae559](https://github.com/rsvalerio/ops/commit/4bae55904d9c9ec11e1c4c77fc9accaa0051328a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) run the sec builtin exclusively in parallel plans (TASK-2263) - ([0342270](https://github.com/rsvalerio/ops/commit/03422708071f287198c845edff05e730c903dc0e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**sec**) skip generic build/dist dirs only where generated beside a stack manifest - ([8bbff87](https://github.com/rsvalerio/ops/commit/8bbff87c551e5aa8319c819879cd93468b78f17c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**text-fixers**) preserve a lone trailing CR terminator in fix_eof - ([8a4f29e](https://github.com/rsvalerio/ops/commit/8a4f29e2de506af97f17111a1f74b34bda23fafb)) - [@rsvalerio](https://github.com/rsvalerio)
- address CodeRabbit review findings on PR #59 - ([0143150](https://github.com/rsvalerio/ops/commit/0143150ad630b47553b578507286229ff3c04037)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 📚 Documentation
- (**about-rust**) state why the coverage cache has no post-init trim - ([8648e88](https://github.com/rsvalerio/ops/commit/8648e889625969d216f5c3c5e329412fc9551cd5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**core**) repair broken intra-doc links in config loader docs - ([4f26e92](https://github.com/rsvalerio/ops/commit/4f26e92a110554015d379c2acde768b01e105ece)) - [@rsvalerio](https://github.com/rsvalerio)
- describe the end state instead of the change journal in comments - ([b9e48ce](https://github.com/rsvalerio/ops/commit/b9e48ce830d1623148467aea09f92114b4e6b040)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about-go**) drop reader-less go.mod local replace collection - ([628d9fa](https://github.com/rsvalerio/ops/commit/628d9fa297d374dba55132867a3edba77fe584a3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**core**) expose sync poison-recovery policy with a hook form (TASK-2258) - ([af532ad](https://github.com/rsvalerio/ops/commit/af532ad627b51f4280caa8b61da0af94443e1a63)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) derive table/ui sanitisation sets from is_unsafe_display_char - ([5da18d4](https://github.com/rsvalerio/ops/commit/5da18d453b3eb74fe3173b12b1b3c46be5ab3723)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) route member guard through shared reject-and-warn - ([9eafb55](https://github.com/rsvalerio/ops/commit/9eafb5550e0be161b10f5bc4f093ed996b6e969f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about**) migrate ArcTextCache onto BoundedLruCache and drop the local lock helper (TASK-2257, TASK-2258, TASK-2260) - ([1b8a5b8](https://github.com/rsvalerio/ops/commit/1b8a5b86eaaf959a6f6470a5b7d21edd0802ceea)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-about-rust**) reach ops_core::sync lock helpers directly (TASK-2258) - ([a2ec4ba](https://github.com/rsvalerio/ops/commit/a2ec4ba04a69d50a756aea5a1fbdcffc67958271)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) remove caller-less apply_with_prefix - ([bfbae28](https://github.com/rsvalerio/ops/commit/bfbae28d9e3d0dbfe916a23b558c0c5421d40e09)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- (**backlog**) file TASK-2271 for the sec generic skip-dir design tradeoff - ([4ab1a98](https://github.com/rsvalerio/ops/commit/4ab1a981485e8bb4a1d9855ea32b5450d096d927)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) close code-review wave 16 (TASK-2265) - ([4eac63a](https://github.com/rsvalerio/ops/commit/4eac63a61363ff380dedbf1785f37fe9b8c50811)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 21 (TASK-2270) - ([65e7a46](https://github.com/rsvalerio/ops/commit/65e7a46fd95163c7acd0816dd9d99f322e0a8c2a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 17 (TASK-2266) - ([13b04cf](https://github.com/rsvalerio/ops/commit/13b04cfde711fc23e461a78a0e3de48df884a954)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 19 (TASK-2268) - ([b3a503a](https://github.com/rsvalerio/ops/commit/b3a503a9ede5d07943aa433a73ef97e4eb37fdee)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) close code-review wave 20 (TASK-2269) - ([bd55a48](https://github.com/rsvalerio/ops/commit/bd55a48c9f14f2bd053652f8df6d517e80356cc7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 18 (TASK-2267) - ([adf4cf3](https://github.com/rsvalerio/ops/commit/adf4cf365dd7b4d33db5c12d0cf67a72a656da18)) - [@rsvalerio](https://github.com/rsvalerio)
- update backlogs tasks - ([02aa032](https://github.com/rsvalerio/ops/commit/02aa032121966eded956b43dca4b131ee19884a1)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.58.0](https://github.com/rsvalerio/ops/compare/14656a611d8c782bb36041b0672ed61155659cc1..v0.58.0) - 2026-09-16
#### 🚀 Features
- (**stack**) activate clean command defaults for node, vite, terraform and ansible - ([14656a6](https://github.com/rsvalerio/ops/commit/14656a611d8c782bb36041b0672ed61155659cc1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🐛 Bug Fixes
- (**stack**) expand ansible clean retry glob via shell - ([54b34e4](https://github.com/rsvalerio/ops/commit/54b34e48cc46b5b544b5a864b20024e3f5c9c6d1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 📚 Documentation
- reflect ansible clean shell command in README contract table - ([0c27fcf](https://github.com/rsvalerio/ops/commit/0c27fcf83401898929f3f51163085bbc473ac453)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- mark clean active in stack command tables - ([7f348c9](https://github.com/rsvalerio/ops/commit/7f348c997a665ed97488d823666076fe18775f30)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code

- - -

## [v0.57.1](https://github.com/rsvalerio/ops/compare/f1056c690ac518c5d502b56547cd70a4d13b4d67..v0.57.1) - 2026-09-13
#### 🐛 Bug Fixes
- (**backlog**) parse folded (>-) block list items in frontmatter - ([f1056c6](https://github.com/rsvalerio/ops/commit/f1056c690ac518c5d502b56547cd70a4d13b4d67)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.57.0](https://github.com/rsvalerio/ops/compare/44166c490535eaeeaab2154a37f217e03d6e5b59..v0.57.0) - 2026-09-13
#### 🚀 Features
- (**config**) add [extend.<name>] sections appending commands to existing composites - ([44166c4](https://github.com/rsvalerio/ops/commit/44166c490535eaeeaab2154a37f217e03d6e5b59)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 📚 Documentation
- describe [extend.<name>] sections - ([31e93cb](https://github.com/rsvalerio/ops/commit/31e93cb350a45be4ba6827f94e57d9b81590dd87)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- add reference to extend feature - ([1308e65](https://github.com/rsvalerio/ops/commit/1308e65070cce11765a0f4cf5470ece15a59128c)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.56.0](https://github.com/rsvalerio/ops/compare/4a11b7018df2f032421c456c8dc8a955334e1edd..v0.56.0) - 2026-09-12
#### 🚀 Features
- (**builtins**) mark file-rewriting ops subcommands exclusive - ([afd68e1](https://github.com/rsvalerio/ops/commit/afd68e10bff33c99ad23287eedc2f5317f5e39aa)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5
- (**runner**) run exclusive steps alone in parallel plans - ([af402f5](https://github.com/rsvalerio/ops/commit/af402f5591c1e1610a12a0260dfd2858bd6fc475)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5
- (**rust-stack**) run verify rewriters alone, then the checks in parallel - ([5adb6be](https://github.com/rsvalerio/ops/commit/5adb6be55190020f592faf51534893a86e30f340)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5
#### 🐛 Bug Fixes
- (**runner**) run a parallel group nested in a sequential plan sequentially - ([4a11b70](https://github.com/rsvalerio/ops/commit/4a11b7018df2f032421c456c8dc8a955334e1edd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5

- - -

## [v0.55.0](https://github.com/rsvalerio/ops/compare/c16a040b623f7f948fffdecde106eaae582eb533..v0.55.0) - 2026-09-12
#### 🚀 Features
- (**engine**) migrate from DuckDB to bundled rusqlite (SQLite) - ([c16a040](https://github.com/rsvalerio/ops/commit/c16a040b623f7f948fffdecde106eaae582eb533)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🐛 Bug Fixes
- (**engine**) address CodeRabbit review on the SQLite migration - ([7c44e59](https://github.com/rsvalerio/ops/commit/7c44e59c88d3e2a21e36bedda456bd918caf555c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code

- - -

## [v0.54.0](https://github.com/rsvalerio/ops/compare/a73255404d8686f4aae3fef9547aee0e444b63b2..v0.54.0) - 2026-09-12
#### 🚀 Features
- (**core**) add shared is_unsafe_display_char predicate for untrusted display text - ([8b730ef](https://github.com/rsvalerio/ops/commit/8b730ef60584a6f422eca80e2f8ac33c91e3776c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about**) distinguish an unregistered units provider from an empty unit list - ([07d1675](https://github.com/rsvalerio/ops/commit/07d16755662a26224dd0dee6195388be1531a1e2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-go**) stop counting local replace targets as modules - ([e35c605](https://github.com/rsvalerio/ops/commit/e35c605bc747a7d6431b921aaef7bceb7a40d28a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-go**) report and roll back unterminated use/replace blocks at EOF - ([d55f1fc](https://github.com/rsvalerio/ops/commit/d55f1fc8ed842c1f6e991ce399bd5f93c5028882)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) fill homepage from the POM url and list modules and subprojects as project units - ([04bdf84](https://github.com/rsvalerio/ops/commit/04bdf849889de4b137a1ead188a1dd7a8ee6a6e0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) depth-gate and deduplicate gradle include entries - ([88c5d58](https://github.com/rsvalerio/ops/commit/88c5d5880ba87cea97d5019c34f2ea80cc731531)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) warn on unterminated pom.xml constructs at end of input - ([6f86180](https://github.com/rsvalerio/ops/commit/6f86180896d7d61c4133f209a62c1312202cb9bb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) report a malformed package.json once per run - ([155fd41](https://github.com/rsvalerio/ops/commit/155fd41a93bd0d0e63165af4fe6d6366cf5dc3da)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-node**) derive module_count from the resolved workspace members - ([f8acefb](https://github.com/rsvalerio/ops/commit/f8acefb038a46cce339212b122a6c6605bc5e67d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) honour only a top-level packages key in pnpm-workspace.yaml - ([d83fe88](https://github.com/rsvalerio/ops/commit/d83fe888648622ad0be49c5f22a5f27c63af8033)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) apply control-char and scheme policies to homepage and drop userinfo authorities - ([f4952ef](https://github.com/rsvalerio/ops/commit/f4952efb896654c0bc498884550463d57a41c8ec)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-python**) derive module_count from the resolved uv workspace members - ([f11bd33](https://github.com/rsvalerio/ops/commit/f11bd339b986e6889bf2cebd9c59bc213c384311)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-python**) degrade non-string project.urls entries per-entry - ([0582276](https://github.com/rsvalerio/ops/commit/0582276dfc054f30923e117c4aebd2b5a31033aa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) refuse .tf files ending inside unterminated constructs - ([3693262](https://github.com/rsvalerio/ops/commit/3693262612fba3bafe892dc7c430ff64b606d0cd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) name the source .tf file in parser and sanitizer warnings - ([49b8951](https://github.com/rsvalerio/ops/commit/49b8951b209e0b3ea23b629a02b930df2557f6d0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) emit createdAt/updatedAt only from parseable frontmatter dates - ([977439a](https://github.com/rsvalerio/ops/commit/977439a4fdb062328f19b216190e83b87c03171a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) surface unreadable lookup directories from Store::find - ([8bb7b97](https://github.com/rsvalerio/ops/commit/8bb7b975450b5a2c4df2ebd7214397add4d760ad)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) make task-file rewrites atomic and crash-safe - ([d29bdf3](https://github.com/rsvalerio/ops/commit/d29bdf3659137962872e193fec3553534e6e189a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) resolve the provider's workspace root with the strict walk - ([54156fe](https://github.com/rsvalerio/ops/commit/54156fe291c26a95830db68b1ce1fd29dec31d7c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) resolve init cwd through the contextual cwd() helper - ([ce3ef01](https://github.com/rsvalerio/ops/commit/ce3ef01865ab53225d189a0274d3da56b725ce0a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) spawn check-json/check-yaml via a shared current_exe resolver - ([b82d276](https://github.com/rsvalerio/ops/commit/b82d27630a35d97adefa0d09b2641c91aa7cad11)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) emit the root package of a hybrid manifest as a review target - ([87fe0b4](https://github.com/rsvalerio/ops/commit/87fe0b4b3f3ae1f4a907240487cef4d975541db2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) surface rollback failures and keep committed sets successful on report write errors - ([cf340d5](https://github.com/rsvalerio/ops/commit/cf340d53369de936bd2f6335f9046ac6ea7799c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) hold the unknown-severity warning to one line per has_issues call - ([59bfa2b](https://github.com/rsvalerio/ops/commit/59bfa2bf5ae0a473768f454c8ddc41bc8f2afcdc)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**deps**) apply the partial-decode-loss guards to exit-0 deny runs and partial upgrade row loss - ([681fdba](https://github.com/rsvalerio/ops/commit/681fdba386174e9873566a025115d8f460755205)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) refuse a symlinked staging parent before hardening it - ([31b2aa1](https://github.com/rsvalerio/ops/commit/31b2aa142479a8f994d832fb83aef7f9f276f0e3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) preserve typed provider timeouts through the ingest orchestrator - ([8d5af77](https://github.com/rsvalerio/ops/commit/8d5af774219b95b1d982fe5247f4e2812170ddff)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) clear provider dispatch state through a Drop guard on panic - ([6c6ea3e](https://github.com/rsvalerio/ops/commit/6c6ea3e1c2c23533874c8c942c8ee8621a45cea7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) preserve the explicit port in normalized remote URLs - ([d03f350](https://github.com/rsvalerio/ops/commit/d03f350ff10ccfde7f68222a39fccec8668c7c18)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) name the offending path in install error contexts - ([edd3eec](https://github.com/rsvalerio/ops/commit/edd3eec2342f5504de9044c14c1fc30fdd7cf2a7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hooks**) share the missing-ops prologue and make the pre-push capture fail closed and bounded - ([94be35f](https://github.com/rsvalerio/ops/commit/94be35f55fcaf40503c8c66cac6a981dc5a204fa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) refuse a cargo-metadata stdout truncated by the subprocess capture cap - ([57eba38](https://github.com/rsvalerio/ops/commit/57eba384b34499b1e1ccfbd61399d9b524f7e0c7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-loc**) enforce the memory cap against the opened handle - ([25d7333](https://github.com/rsvalerio/ops/commit/25d73332ac2cf12da32485590129a040245a6d24)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) keep stale stage files out of fixer candidates - ([d6eac29](https://github.com/rsvalerio/ops/commit/d6eac29d61896384c1db28cde9f8253539c257a8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) document and pin tracked-mode exclusion semantics - ([9aa0b01](https://github.com/rsvalerio/ops/commit/9aa0b01742fcf03390b352c256695ae8a450c00d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) keep single-line CRLF files unchanged in fix_eof - ([c5ae572](https://github.com/rsvalerio/ops/commit/c5ae572c69b30b7d45893c5de6edd8ad1eed2ca5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tfplan**) harden plan-JSON ingress against symlinks, races, and hangs - ([544deb5](https://github.com/rsvalerio/ops/commit/544deb547a425e329e053ec3e0bf19d7a5e5a879)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) clamp the summary separator to the column budget - ([6819169](https://github.com/rsvalerio/ops/commit/68191696a56beae9c8bf5168ac31d0196240303e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**tokei**) sort flattened records by file and language for byte-stable output - ([db8d49d](https://github.com/rsvalerio/ops/commit/db8d49d076fd6dd88d31e21fbc71c6b814c64ac8)) - [@rsvalerio](https://github.com/rsvalerio)
- address code-review findings across extensions and crates - ([82dfa8a](https://github.com/rsvalerio/ops/commit/82dfa8a42d83c5ce2f31665929dc399b9ea0a23b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚡ Performance
- (**core**) bound the stack-detect canonicalize cache with FIFO eviction - ([1f2ae6a](https://github.com/rsvalerio/ops/commit/1f2ae6acea543d26f5b9493bc3d83d082b985f08)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) buffer task-file writes and stop the claim re-check at the first conflict - ([6299367](https://github.com/rsvalerio/ops/commit/6299367a04ce3ce66d545629b74b15073a2d6bb0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) drop the redundant BufReader in checksum_reader - ([c1f9286](https://github.com/rsvalerio/ops/commit/c1f9286e0bfaac75b5dca372dc29d9daa330acc7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) make the query_project_row error context lazy - ([7a0bfc3](https://github.com/rsvalerio/ops/commit/7a0bfc3bf723fbf4f572e2125935ec95be7c6ea7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) take plan and scheduling flags from one expand walk - ([85f67f5](https://github.com/rsvalerio/ops/commit/85f67f53dcd14020c62d73e6014107d86ed117c6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) scan before allocating in fix_trailing - ([6cb3a2d](https://github.com/rsvalerio/ops/commit/6cb3a2d09f36633c8836dcb5642c8a9e17752cd7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) resolve the colour gate once per render entry point - ([c055cb4](https://github.com/rsvalerio/ops/commit/c055cb43481510b2b7fa4367280a57e9ddfd5063)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) count candidates directly instead of re-walking via get_statistics - ([56c115e](https://github.com/rsvalerio/ops/commit/56c115e11b07bcfd20ebb23961c2975ecc35c1b7)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**about**) document the about extension surface and explain every must_use - ([7a5a445](https://github.com/rsvalerio/ops/commit/7a5a445e5de1c72cba65104fbadbd9d2f130bf20)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-go**) state the go.mod grammar, traversal and go.work precedence rules - ([559304a](https://github.com/rsvalerio/ops/commit/559304a98575f4c1523b46940e7380b4b30fcfc6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-java**) describe the Maven and Gradle parsing rules as they stand - ([d8fc5b4](https://github.com/rsvalerio/ops/commit/d8fc5b4c816c8af94a12d8d0c6e0f5837b2d25ca)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-node**) state the URL and package-manager rules as current behaviour - ([0c90c85](https://github.com/rsvalerio/ops/commit/0c90c85a6e657d5a5152240008401588202796d1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-python**) state the URL and license normalisation policy once - ([f74b0c2](https://github.com/rsvalerio/ops/commit/f74b0c243ba274453d47f6fa014b6b272df25075)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-rust**) document the manifest-cache member-set freeze contract - ([e779406](https://github.com/rsvalerio/ops/commit/e779406ad3079ed8794f20485068efe078414845)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) document the nearest-ancestor workspace rule and pin it with a test - ([599ae9c](https://github.com/rsvalerio/ops/commit/599ae9c334ca623e2cb1d67d086e1339d598e85e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**cargo-toml**) correct the lenient-walk mechanism in the strict-vs-lenient test - ([8c89ba1](https://github.com/rsvalerio/ops/commit/8c89ba1118a35a2fe8285fcddc8ff5945b5757f4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) keep the about subcommand rationale out of user-facing help - ([513c594](https://github.com/rsvalerio/ops/commit/513c59450bd5f2b889a302877c31c8ee81bdc8cc)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**core**) add crate-level docs and summaries for the extension surface - ([8c17218](https://github.com/rsvalerio/ops/commit/8c17218e848481af750cc10e61a858f04b5f20a5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**deps**) describe the current parsing and formatting contracts - ([01e6750](https://github.com/rsvalerio/ops/commit/01e6750dc4379ecab3a13eca8fb1abf6f1e4e9f4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**extension**) drop the doc-anchor module and the design-journal essays - ([9b9a681](https://github.com/rsvalerio/ops/commit/9b9a68176b7567a262dbb12f1a32067854e5ed0d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**extension**) point the data.rs split note at the right modules - ([fcbe380](https://github.com/rsvalerio/ops/commit/fcbe380cc264ef1493886f1cdce0a1279752393b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**extensions**) add doc summaries across the cargo, deps, loc, duckdb and tokei surfaces - ([70cc2d1](https://github.com/rsvalerio/ops/commit/70cc2d1d9c079b35698af70c1fad8dd0ea4f339e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**extensions-rust**) describe the end state in cargo-update, loc, metadata and create-review-tasks - ([871148a](https://github.com/rsvalerio/ops/commit/871148ab6d65f0ea69c7e4a5b11d0e23748d396f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**hooks**) describe the enduring hook properties without task history - ([c78a2d2](https://github.com/rsvalerio/ops/commit/c78a2d2b11c04e1600b98660700a654fd7a27b7c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**loc**) stop public docs linking at pub(crate) counter items - ([d2ae475](https://github.com/rsvalerio/ops/commit/d2ae475152881886d448f15908a6b8e87b10fce5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**runner**) state the current contracts and emit log values as named fields - ([32ed369](https://github.com/rsvalerio/ops/commit/32ed369d686af6ee9cc9d3c8af9d77a54b9ebf41)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**terraform**) open every doc with what the item does - ([79877e7](https://github.com/rsvalerio/ops/commit/79877e7d0b399669df3d5c1e594c3a5f9ff5a25e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**text-fixers**) state the guarantees the fixers make today - ([72b87ae](https://github.com/rsvalerio/ops/commit/72b87ae813adf760ad72213527d1146556eaff19)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🧪 Testing
- (**about-go**) exercise GoUnitsProvider and the extension's registrations - ([cce7641](https://github.com/rsvalerio/ops/commit/cce764141bf88e852bf0438ae71f38daaa93a9f4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) cover both extensions' factories, registrations and about-fields - ([e0d83bc](https://github.com/rsvalerio/ops/commit/e0d83bcc84b566725faed4bbd2b6bc246c4d49ff)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) cover register_data_providers and the linkme factory - ([becc17d](https://github.com/rsvalerio/ops/commit/becc17d43222f154ed2f82bcfe4a3f6d7fad3f5a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-python**) assert the malformed-root warn and add its recovery field - ([f615793](https://github.com/rsvalerio/ops/commit/f615793f7dadb7904c2b513af243cc3f87de441a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-python**) exercise PythonUnitsProvider and the extension's registrations - ([a12117b](https://github.com/rsvalerio/ops/commit/a12117b9f99ed2c630b508bf259cb940157ca708)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) canonicalize workspace_fixture root for symlinked TMPDIRs - ([d84b70a](https://github.com/rsvalerio/ops/commit/d84b70a1e11cd0ea7b438d572fea6e763bfbbbcb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**about-rust**) cover per_crate_units and every RustCoverageProvider::provide arm - ([f01d088](https://github.com/rsvalerio/ops/commit/f01d088e7aaa5fcc7b623468402d7d185f29a507)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) surface skipped test preconditions instead of passing vacuously - ([ac3c5f7](https://github.com/rsvalerio/ops/commit/ac3c5f7ed2779466eb9cc1f2512c9d427dc4159a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks-rust**) drive the registration test through the engine's lookup key - ([643b21d](https://github.com/rsvalerio/ops/commit/643b21de2f5f7e835865878df91e931c93f4f7c0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) move the public-API suite to tests/ - ([b602f78](https://github.com/rsvalerio/ops/commit/b602f7865cb9ece2744bfaa537943838996bf636)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) scope the control-byte test to the drop behaviour - ([8542ff6](https://github.com/rsvalerio/ops/commit/8542ff6b53badc1b8bb04bc65334782b4870c1bb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) skip the re-exec output-cap child when run without its parent - ([4ba5d77](https://github.com/rsvalerio/ops/commit/4ba5d77875f655eeab4a5034662e37b32e01bd65)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**metadata**) pin the cap-guard NULL shape instead of the 100-MiB error text - ([c8d972b](https://github.com/rsvalerio/ops/commit/c8d972bb866a4743f0a4f6a7afd09c8e66de8d04)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python-about**) use ops_about::test_support::write_file instead of a local copy - ([ddb3511](https://github.com/rsvalerio/ops/commit/ddb351192ef367f64bbc28e24c8609d5695063fb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**run-before-commit**) harden missing-ops PATH, serialise spawners, pin HOOK_CONFIG - ([ee1b91d](https://github.com/rsvalerio/ops/commit/ee1b91daf348d8543b6431a5785cbf674ede366f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-push**) make the missing-ops probe unconditional and serialise spawners - ([ad6b345](https://github.com/rsvalerio/ops/commit/ad6b34572c93f2cd7110e648ee0e3d3ce04a740c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) serialise the OUTPUT_BYTE_CAP memoization test - ([9919a2c](https://github.com/rsvalerio/ops/commit/9919a2c21cbbf30af0b07d88ceb15e286be9f749)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) stage the zero-counts fixture through IngestDir::write_atomic - ([a7b7928](https://github.com/rsvalerio/ops/commit/a7b7928f84ecf501ddeac8689e817d56e7152ec7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) bind the schema to CoverageRow and cover provide/provide_from_db - ([33c7714](https://github.com/rsvalerio/ops/commit/33c7714ea338375b0669d51dcdfa1759f7313d68)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**lints**) forbid unsafe code in ops-theme, ops-backlog, and ops-extension - ([f963394](https://github.com/rsvalerio/ops/commit/f96339476e257e667660a5b1859a3a4985d32f6d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**miri**) run Miri over the core and runner unsafe in CI - ([b129c10](https://github.com/rsvalerio/ops/commit/b129c10096c7cf86fb3b6217f04537a26380a687)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) emit warn values as structured fields instead of interpolating them - ([7e329c7](https://github.com/rsvalerio/ops/commit/7e329c7027e6ea2cfebe8375d415d92342b71605)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about**) explain the BoundedLruCache must_use attributes - ([0519d41](https://github.com/rsvalerio/ops/commit/0519d413bbcaf153a15c92f0e893ca43d36ecfc0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about**) drop root re-exports that duplicate the subpage module paths - ([60d735d](https://github.com/rsvalerio/ops/commit/60d735d762ff7906dd3ee1905a6f0d3cc8ab9119)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about**) own the LRU cache scaffold in ops_about::lru::BoundedLruCache - ([0dfab8a](https://github.com/rsvalerio/ops/commit/0dfab8a1cb0a7c4a8feed9e90330beabd29bc0b8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**about**) route contains_control_chars through the shared display-safety predicate - ([cdb6a7c](https://github.com/rsvalerio/ops/commit/cdb6a7c3e9d17c0ebd04ac51a38f32cdc3345272)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) unify the SEC-14 member-safety reject-and-warn breadcrumb - ([86e9139](https://github.com/rsvalerio/ops/commit/86e91394af99c5657825c326dd9eb2347edaa0f3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) move the unchecked-items constructor into model.rs as AcItem::unchecked_all - ([5936104](https://github.com/rsvalerio/ops/commit/5936104d7bbc10070e7f81087aa6e788d2420581)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) split run_edit into frontmatter-edit, body-edit helpers - ([cd5fb8b](https://github.com/rsvalerio/ops/commit/cd5fb8b60d9ae7f2d37bcc65c2b9caf7ec443985)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) group push_scalar_fields extras-derived scalars into a named struct - ([39c94b2](https://github.com/rsvalerio/ops/commit/39c94b29fd95fc3a1fd55c3a099aa10e79dd7510)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) make the view/list output mode a single OutputFormat field - ([83773a1](https://github.com/rsvalerio/ops/commit/83773a1c22860c16763886679812a6abc5142837)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-update**) carry each action's versions in its own UpdateEntry variant - ([949f63f](https://github.com/rsvalerio/ops/commit/949f63f80bf9ebd01913c45ba15cb30121a8d614)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) enforce the check report with must_use and document the surface - ([cdca75b](https://github.com/rsvalerio/ops/commit/cdca75bf7fca1407dbcfb0412450824bd973968c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**config-checkers**) single-source MAX_NESTING_DEPTH from the json checker - ([1523bd7](https://github.com/rsvalerio/ops/commit/1523bd765c1964aee3add4027b5f6eeec42f4099)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) read candidates through the shared bounded-read pipeline - ([efaa153](https://github.com/rsvalerio/ops/commit/efaa153f5673a2a10099e34a7c6bf9d46f187d26)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add the shared bounded-read pipeline for file-walking extensions - ([1772f69](https://github.com/rsvalerio/ops/commit/1772f696e1670243e5a88fc8a04db32d345804fc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) trim the re-exported surface and reject unknown provider fields - ([ea75ad8](https://github.com/rsvalerio/ops/commit/ea75ad8fc860117365551d08f37f003f0ac98e60)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**create-review-tasks**) render task files through the ops-backlog TaskDoc renderer - ([35aa9a3](https://github.com/rsvalerio/ops/commit/35aa9a32be09f7bb8306d0a2e763ec681eec7da3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**deps**) route every deny section through one severity_section_row scaffold - ([bbd9e0a](https://github.com/rsvalerio/ops/commit/bbd9e0a5efbbaf2fd94d2a6a83de8ead20141667)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**duckdb**) share the sidecar relativize_path policy via ops_duckdb::sql - ([c311baa](https://github.com/rsvalerio/ops/commit/c311baafe85521c79da69cec36fd15021bc4e169)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**extension**) split data.rs into data, context, deadline, db_handle - ([7a504d7](https://github.com/rsvalerio/ops/commit/7a504d770bd67b9e12eafa50535a13af1209e158)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**git**) give each public item one canonical path and document the surface - ([c2549d2](https://github.com/rsvalerio/ops/commit/c2549d2be282e579be40d2d958d58fdec2331d14)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**git**) drop dead crate-root cast allows, reason the unwrap allow - ([041aa17](https://github.com/rsvalerio/ops/commit/041aa17a9e6216c2b1617f6fceb332d622140454)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**git**) consume the shared display-safety predicate and name the full rejection policy in the dropped-url warn - ([defb383](https://github.com/rsvalerio/ops/commit/defb3831308322f7013ca58239f717b41df93e1d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**go**) unify set_module and set_go_version on one first-wins directive setter - ([33b087e](https://github.com/rsvalerio/ops/commit/33b087e3149908a127677dc7c67d397c54faa634)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**hook-common**) collapse duplicate hook-config paths and document the wrappers - ([1e14376](https://github.com/rsvalerio/ops/commit/1e14376741e99f225755a5b865a6e14f72c63f97)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**loc**) narrow count_source, count_fallback, MAX_NESTING_DEPTH to pub(crate) - ([1902d5e](https://github.com/rsvalerio/ops/commit/1902d5eccd5930c63c53f78df715c455d915a588)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**metadata**) narrow the METADATA_MAX_BYTES consts to pub(crate) - ([baceb1e](https://github.com/rsvalerio/ops/commit/baceb1e41c2ce6b47aa4456435d638775f77a304)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**plan**) thread the pipeline env as a value so tests stop mutating the process env - ([501fdf7](https://github.com/rsvalerio/ops/commit/501fdf7d8a3a3bdb5a716ba510c92d39ffbd532f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) re-export looks_like_secret_value under its own name - ([cb86d04](https://github.com/rsvalerio/ops/commit/cb86d0480dd4ea7e30ec9cdb7161be186f2a0507)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**runner**) remove the dead canonical_id store-walk copy - ([50e9adb](https://github.com/rsvalerio/ops/commit/50e9adb21f65783ae132e2177a325a60f344e657)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**runner**) thread exec handles through ExecEnv; drop dead canonical_id - ([b20565f](https://github.com/rsvalerio/ops/commit/b20565ff8197ca1c91311988c2ee00189fe62e5d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**terraform**) share the heredoc body tracker between strip_comments and scan_line - ([c89723f](https://github.com/rsvalerio/ops/commit/c89723fd9c96695ba67d3ea37ac9ce38f2e1708d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**text-fixers**) enforce FixerReport with must_use instead of the entry points - ([5593970](https://github.com/rsvalerio/ops/commit/5593970c68ee67bf27f1ef4a1bc654b0a0752d36)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**text-fixers**) read candidates through the shared bounded-read pipeline - ([81df84c](https://github.com/rsvalerio/ops/commit/81df84cc29d5259ab5aeaa6f8a45a6979cfc2002)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tfplan**) drop duplicate re-exports and document the plan model - ([4942098](https://github.com/rsvalerio/ops/commit/494209807bb9804aa0076d8803b69430ac27c05c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**theme**) make ops-theme the workspace's single ANSI grammar and expose strip_ansi_preserving_raw - ([63fedaa](https://github.com/rsvalerio/ops/commit/63fedaa24b09e90c2b7dcba22329dd29eea45b70)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**theme**) return the template-overhead diagnostic instead of warning in new - ([4207fcb](https://github.com/rsvalerio/ops/commit/4207fcb3323e2e261dab425f5b57358032b71705)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) split scan_tokei into validate, collect, and screen helpers - ([3ba9ee0](https://github.com/rsvalerio/ops/commit/3ba9ee06b3a775f3a7027ddb9775d45a252c1554)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 14 (TASK-2248) - ([b8c68c0](https://github.com/rsvalerio/ops/commit/b8c68c096657d9e4dd5bda0b66553c1af959a5fb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close code-review wave 13 (TASK-2247) - ([f11ced9](https://github.com/rsvalerio/ops/commit/f11ced9bb3673fc9a5abb4c2f961d36c6131ce58)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) file wave 8 follow-ups (TASK-2258, TASK-2259, TASK-2260) - ([21f95ec](https://github.com/rsvalerio/ops/commit/21f95ecbed20e88555dfa502953d598cc5ed76fb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close code-review wave 8 (TASK-2242) - ([29c67b0](https://github.com/rsvalerio/ops/commit/29c67b036d974645d5168500146d2d767a82117b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close code-review wave 7 (TASK-2241) - ([77f107b](https://github.com/rsvalerio/ops/commit/77f107b8265e0d6f1caa45a025160140bb599ed6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 12 - ([ee8deed](https://github.com/rsvalerio/ops/commit/ee8deed6c4a7c979828591fcf9099fb7966d4344)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) close code-review wave 10 (TASK-2244) - ([957f091](https://github.com/rsvalerio/ops/commit/957f0915b7ddc9a8aae81199a744eee2e794897b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 9 - ([1a75a95](https://github.com/rsvalerio/ops/commit/1a75a95876279e59c427867cb501f27e0431dc8d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave TASK-2240 (provider-wiring-coverage) - ([f8633fe](https://github.com/rsvalerio/ops/commit/f8633fe3fd769a80cf6f09f3a22942882488fb68)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave TASK-2235 (path-and-resource-safety) - ([59d39c8](https://github.com/rsvalerio/ops/commit/59d39c8161b4ab3d1bad9cfb2110128cea8f08cb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) apply task-file schema migration (assignee -> parent_task_id) - ([a8a7ebf](https://github.com/rsvalerio/ops/commit/a8a7ebfdb8d5928819b5d5294b6a92acc6e98bbe)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) close code-review wave 5 - ([f508682](https://github.com/rsvalerio/ops/commit/f5086823235918144c690aac0c6e7859d5c0ee58)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 4 - ([0435d7f](https://github.com/rsvalerio/ops/commit/0435d7f3b17abcd02741e7484b938a49a643654d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 3 - ([cfd57e6](https://github.com/rsvalerio/ops/commit/cfd57e6d0b8fddc233c9cd4096165a89d4e500d2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 11 - ([e19161d](https://github.com/rsvalerio/ops/commit/e19161db8a9c3682bf4955bdf23526de47b2eb18)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 2 - ([773e2d0](https://github.com/rsvalerio/ops/commit/773e2d0d7dfc954488e3c1ec8358a53b26ca2653)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 15 - ([87e82ea](https://github.com/rsvalerio/ops/commit/87e82ea65bc98ab2255146badbaa0d2038ee4d1e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) strip trailing whitespace baked into task-2076 - ([969b689](https://github.com/rsvalerio/ops/commit/969b6899ba15a22128511f9ed03f647d778f8c09)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- ignore ops text-fixer staging files left by interrupted runs - ([e814140](https://github.com/rsvalerio/ops/commit/e814140b7e14d0e6817c82faecaf7573a53a4974)) - [@rsvalerio](https://github.com/rsvalerio)
- save backlog tasks - ([a732554](https://github.com/rsvalerio/ops/commit/a73255404d8686f4aae3fef9547aee0e444b63b2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🎨 Styling
- (**about-terraform**) wrap overlong return in extract_required_version - ([5def80e](https://github.com/rsvalerio/ops/commit/5def80e179200c4f6193bbadac23af85e475b39a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.53.0](https://github.com/rsvalerio/ops/compare/709a80c0c21d3cdb10598f1336e6551b3f94886a..v0.53.0) - 2026-09-07
#### 🚀 Features
- (**backlog**) add per-task definition of done and wave commands - ([709a80c](https://github.com/rsvalerio/ops/commit/709a80c0c21d3cdb10598f1336e6551b3f94886a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) read legacy wave links and reject double-claimed members - ([107adf1](https://github.com/rsvalerio/ops/commit/107adf12f576e8af91401be1a3206526767662b5)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.52.0](https://github.com/rsvalerio/ops/compare/a44e605280d004d7ef475eada7bdc414b373f509..v0.52.0) - 2026-09-07
#### 🚀 Features
- (**backlog**) add about overview with status matrix and metrics - ([f8d8eea](https://github.com/rsvalerio/ops/commit/f8d8eea44464d830f6a3abea25aeb192a4175654)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) scan every task directory with locations - ([a44e605](https://github.com/rsvalerio/ops/commit/a44e605280d004d7ef475eada7bdc414b373f509)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) expose the backlog overview as ops about backlog - ([5c65abd](https://github.com/rsvalerio/ops/commit/5c65abd3659bb30f8660e07863e2004631cac284)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) resolve readiness dependencies case-insensitively - ([58fa78d](https://github.com/rsvalerio/ops/commit/58fa78d8d24a0ee90c3770672593fadd2fb41212)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code

- - -

## [v0.51.0](https://github.com/rsvalerio/ops/compare/eefacbf914a0d90f305648afe223cdf8940cf040..v0.51.0) - 2026-09-06
#### 🚀 Features
- (**backlog**) confirm before moving tasks in cleanup - ([a30d6f5](https://github.com/rsvalerio/ops/commit/a30d6f5fbd7d1407ea3bf26166f0fdc0ca976eb5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) add cleanup command moving aged done tasks to completed - ([a99fabe](https://github.com/rsvalerio/ops/commit/a99fabebc92e5896f4096e248fa44b91c46c0437)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) claim cleanup destinations atomically, no replace - ([b15ab3d](https://github.com/rsvalerio/ops/commit/b15ab3d76a38be2951f4f633a6e703bd6f7413ae)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) preflight cleanup destinations before the first rename - ([eecabd2](https://github.com/rsvalerio/ops/commit/eecabd27c2bdd26292c5cc666aba6cc91b52123d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 📚 Documentation
- (**backlog**) state cleanup move atomicity precisely - ([04eeae0](https://github.com/rsvalerio/ops/commit/04eeae06d3579cdc0e48c14bdd0ffb5ea13e573e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
- (**backlog**) scope cleanup all-or-nothing claim to preflight collisions - ([6c68e5a](https://github.com/rsvalerio/ops/commit/6c68e5af8c6007e47ec1576cde2d05af2c5fc12c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### ⚙️ Miscellaneous
- update backlog tasks - ([eefacbf](https://github.com/rsvalerio/ops/commit/eefacbf914a0d90f305648afe223cdf8940cf040)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.50.0](https://github.com/rsvalerio/ops/compare/efa5bdf4ef75deb2446ed4f00b81bceb78016e8d..v0.50.0) - 2026-09-06
#### 🚀 Features
- (**rust-stack**) add doc command that fails on broken intra-doc links - ([efa5bdf](https://github.com/rsvalerio/ops/commit/efa5bdf4ef75deb2446ed4f00b81bceb78016e8d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- resolve every broken intra-doc link in the workspace - ([da717e6](https://github.com/rsvalerio/ops/commit/da717e6b3413ad1791988e470a0f798272cbcb1d)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.49.0](https://github.com/rsvalerio/ops/compare/820b57830865ab3d327da15a2fab1bb6c557dd11..v0.49.0) - 2026-09-06
#### 🚀 Features
- stop running ignored test per default on rust stack - ([820b578](https://github.com/rsvalerio/ops/commit/820b57830865ab3d327da15a2fab1bb6c557dd11)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.48.0](https://github.com/rsvalerio/ops/compare/70b68e99a33f821286eaf2af1039d22b60a88d91..v0.48.0) - 2026-09-06
#### 🚀 Features
- (**backlog**) add native ops backlog task management - ([405857e](https://github.com/rsvalerio/ops/commit/405857ee15576194799acff9839fafe8262f57c2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**backlog**) apply CodeRabbit review fixes - ([0f776c2](https://github.com/rsvalerio/ops/commit/0f776c284d3bd6fe9c325b406d05e798dcd1d56c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Code
#### 🧪 Testing
- resolve tempdir roots through macOS's symlinked /var prefix - ([70b68e9](https://github.com/rsvalerio/ops/commit/70b68e99a33f821286eaf2af1039d22b60a88d91)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**create-review-tasks**) reuse ops-backlog primitives - ([8236f66](https://github.com/rsvalerio/ops/commit/8236f66fe3c34e00452fcaa541b3571acbca4a06)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.47.1](https://github.com/rsvalerio/ops/compare/b43006bca08049ec95391685a6bc36347d5901ad..v0.47.1) - 2026-09-03
#### 🐛 Bug Fixes
- (**duckdb**) verify staged JSON identity before DuckDB reads it by path - ([61497bf](https://github.com/rsvalerio/ops/commit/61497bfc48894c37e0c6e5d7e196fcf97171240d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-about**) keep a bare `.` exclude prefix out of the wildcard case - ([23f5e3e](https://github.com/rsvalerio/ops/commit/23f5e3ef7572cc51cc5a755962d21cbe33f985b8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-about**) emit resolved workspace members in one canonical spelling - ([b43006b](https://github.com/rsvalerio/ops/commit/b43006bca08049ec95391685a6bc36347d5901ad)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) bound the cargo llvm-cov wait by the provider deadline - ([9201c15](https://github.com/rsvalerio/ops/commit/9201c150e914ece55cb5a3e58f94b7dc748ee743)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**test-coverage**) resolve the llvm-cov ceiling the way the code does - ([a4a7b79](https://github.com/rsvalerio/ops/commit/a4a7b790883328c5aca36414c4cccd1390c740e2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**test-support**) capture tracing through the shared harness - ([db125fa](https://github.com/rsvalerio/ops/commit/db125fa9e302b7b64796e74905921f6c5957e498)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-2065 through TASK-2069 - ([be3abf2](https://github.com/rsvalerio/ops/commit/be3abf233d2d4412a7c66e20c24e7084a2731ff7)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.47.0](https://github.com/rsvalerio/ops/compare/8752701ea542179823ca40e384ad75b68a5281ae..v0.47.0) - 2026-08-29
#### 🚀 Features
- (**config**) add [data] provider_budget_secs for the provider dispatch budget - ([6a4a759](https://github.com/rsvalerio/ops/commit/6a4a759ca5bc6085d78b03c5fc0869db3a2c4f57)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about-rust**) exclude members nested under a literal exclude entry - ([b564244](https://github.com/rsvalerio/ops/commit/b564244c166e82639f88d08dbc3d0c5694e9d1a3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) stage ingest data through a verified directory handle - ([4c6b4e0](https://github.com/rsvalerio/ops/commit/4c6b4e0573f8d9610b04a0a93db5e9453f4eb921)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) let the tokei and rust-loc walks abort on the dispatch deadline - ([0f9eb65](https://github.com/rsvalerio/ops/commit/0f9eb6557c44b46fa70ed2a371b0518129386cbe)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-loc**) poll the deadline inside the streaming line count - ([a9440b5](https://github.com/rsvalerio/ops/commit/a9440b58b7b803268837f1984eb19f55b0ed9ad1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🧪 Testing
- (**run-cmd**) assert signal shutdown and disposition reset in one test - ([bd1f280](https://github.com/rsvalerio/ops/commit/bd1f280a406c72bc651a8a48e4453be1f93f3ebc)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**clippy**) lint the default-feature build alongside --all-features - ([47f0a44](https://github.com/rsvalerio/ops/commit/47f0a44a4943fb2394646bb653f6e9f3a2e277d3)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about-terraform**) recognise heredoc openers in one place - ([f084560](https://github.com/rsvalerio/ops/commit/f084560564c6f8e16c71c2572a532a3ec73bbbc5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-support**) capture tracing through the shared harness - ([9fabca6](https://github.com/rsvalerio/ops/commit/9fabca693ac28b1c5be008fc0b7c6c997079763b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-utils**) collapse the four env-var guards onto one - ([73cbef9](https://github.com/rsvalerio/ops/commit/73cbef903bba9f5dd088b5948fb1afed4ca45d6a)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 190 - ([782d8d1](https://github.com/rsvalerio/ops/commit/782d8d1e89d29c6ef42979af7e304168f9050c9d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 189 - ([27d0f02](https://github.com/rsvalerio/ops/commit/27d0f028ef161f7a502d5c49d296502fe83a100c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 192 - ([d1c71d2](https://github.com/rsvalerio/ops/commit/d1c71d2457283d1376a339693ae38b966b083855)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 191 - ([4de8586](https://github.com/rsvalerio/ops/commit/4de85861a9d0c0e93d90230fe284eab79ca30ad8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 193 - ([115e046](https://github.com/rsvalerio/ops/commit/115e0461ba0d5e3409cd05e15a4f02a1636a26a2)) - [@rsvalerio](https://github.com/rsvalerio)
- save backlog tasks - ([8752701](https://github.com/rsvalerio/ops/commit/8752701ea542179823ca40e384ad75b68a5281ae)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.46.0](https://github.com/rsvalerio/ops/compare/35b65b967ad5e82e0c0f70612f8490074c0fd5f9..v0.46.0) - 2026-08-29
#### 🚀 Features
- (**about-rust**) expand workspace.exclude globs like members globs - ([6189b63](https://github.com/rsvalerio/ops/commit/6189b631613ab35423b6d192e89bd8743314b680)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) make the post-exit capture drain deadline operator-tunable - ([c78b318](https://github.com/rsvalerio/ops/commit/c78b318ecce77812275980e68d33433c28afb8c8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🐛 Bug Fixes
- (**about**) make the duckdb-off enrich_from_db stubs const fn - ([cf8f935](https://github.com/rsvalerio/ops/commit/cf8f935bf78749211af428b91e5e724e92941013)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) log a non-Rust directory at debug instead of warn - ([6911339](https://github.com/rsvalerio/ops/commit/691133978944f873d6c9b26527c6f6f88b0c0e92)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) match heredoc terminators with real UAX #31 tables - ([62b151b](https://github.com/rsvalerio/ops/commit/62b151b9fa892a6dd90955f5bdab6c16164a0cd2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-terraform**) honour heredoc spelling and Unicode terminators - ([3d158f3](https://github.com/rsvalerio/ops/commit/3d158f3269a2be340a5cbfc1ff8bb9cf4d58bc8c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-terraform**) skip heredoc bodies in the HCL scanner - ([5bf47a5](https://github.com/rsvalerio/ops/commit/5bf47a51d63c571e37db6024a36c93a5a5652f4a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) reject a workspace manifest that resolves outside its own directory - ([eb7bc68](https://github.com/rsvalerio/ops/commit/eb7bc68031dc0f397f37ab082d77abee0c19268b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) let a second Ctrl-C force-quit a wedged shutdown - ([d039170](https://github.com/rsvalerio/ops/commit/d0391700dbdf0f32822f8e9ec7e700522520f33d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**core**) explain an intermediate-component symlink refusal in the logs - ([d98c53d](https://github.com/rsvalerio/ops/commit/d98c53df07c7c19dab222fd72e0696f66961c2a5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) sanitise untrusted text in every OpsTable cell - ([034ee47](https://github.com/rsvalerio/ops/commit/034ee475ac254475814da7f0b43b704aac014235)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) probe cargo tools in the caller's working directory - ([c5eefeb](https://github.com/rsvalerio/ops/commit/c5eefeb44b554e10c91eb97470c8b63c36f0aab6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) require a trusted owner for a sticky ingest staging parent - ([25195f9](https://github.com/rsvalerio/ops/commit/25195f9ac5d52945f8b3c2f21148a4f1d1647350)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**duckdb**) make the ingest staging parent unwritable to other principals - ([a9be82e](https://github.com/rsvalerio/ops/commit/a9be82e787f5a57a873891ffc946b624a011f48e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) reborrow the handle as &dyn DuckDbHandle before downcasting - ([5c48b46](https://github.com/rsvalerio/ops/commit/5c48b466668ba13b489f8af5f36e83bf31bd4771)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**extension**) raise the provider budget above the coverage timeout - ([f9eff86](https://github.com/rsvalerio/ops/commit/f9eff8611f212a5fc6f155c859e5c4aecbb76b47)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**extension**) bound provider dispatch in time and stop DataProviderError skipping its cause - ([de298a6](https://github.com/rsvalerio/ops/commit/de298a665829875a88d7a5d4a6eae5c692f2015a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) floor the gitdir containment anchor below the filesystem root - ([688c946](https://github.com/rsvalerio/ops/commit/688c94614e7aec0fd569c0b01bc75ed8837008e5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) remove the staged metadata.json on every load exit - ([1ef9dc5](https://github.com/rsvalerio/ops/commit/1ef9dc5b300d15b82b2c65a9a3d2d87f355c3c24)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**runner**) render config-derived command ids and aliases with Debug in logs - ([76ac565](https://github.com/rsvalerio/ops/commit/76ac565eddff038c0c3dd48dc9dd7fe2b94656a6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**theme**) measure and paint tab as one column - ([f621ca8](https://github.com/rsvalerio/ops/commit/f621ca8c705eeb8c8cab434bbe82ec12e8784e8e)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**about-rust**) memoize the workspace-root walk per cwd - ([eda04d6](https://github.com/rsvalerio/ops/commit/eda04d6fcf8f3948b3519b5fcdf0d3eb0ca51f35)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**clippy**) describe layer 2 as per-crate rather than a block every root carries - ([5883434](https://github.com/rsvalerio/ops/commit/5883434b93c3412cb5faa9046e86029bea687c29)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) note that the Arc-receiver pin depends on the trait being in scope - ([6977807](https://github.com/rsvalerio/ops/commit/6977807fcc871260e579bff53717136f4e3700a0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**extension**) record why the DuckDbHandle blanket impl stays - ([7e2f508](https://github.com/rsvalerio/ops/commit/7e2f508669aac5f18ca780a6b382600a8409a521)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**runner**) record why the post-kill drain grace stays a fixed constant - ([24af3e8](https://github.com/rsvalerio/ops/commit/24af3e832b029bef18b1c6cad8d7a20f8adac537)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**rust-loc**) state why EXCLUDED_DIRS prunes at any depth - ([6b42d7e](https://github.com/rsvalerio/ops/commit/6b42d7e0451606ec32f8954214333a42f3f78047)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**about-rust**) serialise the workspace-root cache against manifest tests - ([8a839df](https://github.com/rsvalerio/ops/commit/8a839df782023bd3a371cf6c6648f7956f938653)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**cli**) run create-review-tasks, run-before-push and deps as commands - ([3904d8d](https://github.com/rsvalerio/ops/commit/3904d8da5c457e00c34c8619e6cf944774cebcdd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) pin the deps --refresh flag through to DepsOptions - ([10bfdb8](https://github.com/rsvalerio/ops/commit/10bfdb85f5be243b0e9f621fb2db7bbeefc544eb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) model the installed /bin/sh hook and derive the truncated prefix - ([e0f7b02](https://github.com/rsvalerio/ops/commit/e0f7b020018393e9586d3fc1bc126ea312bc5566)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**about-node**) drop the unused anyhow and ops-git dependencies - ([bf0d846](https://github.com/rsvalerio/ops/commit/bf0d846bcbc4e818c0de68bfa0c9a65c92f1e099)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) re-export the shared tracing harness instead of redefining it - ([670dc4a](https://github.com/rsvalerio/ops/commit/670dc4a55a8eb4a52f461ca8df19f276c98a52b0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-python**) replace capture_warns with the shared capture_tracing - ([fc124a6](https://github.com/rsvalerio/ops/commit/fc124a61e237b784451ae0558f546a526ffc0b5e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) route the coverage-provider warn captures through capture_tracing - ([98cf7cb](https://github.com/rsvalerio/ops/commit/98cf7cbf76e197b5002647153536d16de8c182fd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) drop the local tracing-capture and CwdGuard copies - ([2586631](https://github.com/rsvalerio/ops/commit/258663193579dbdeeae5f17b2dde109f8a1c3dbc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) make test_utils the one home for the tracing and cwd harnesses - ([2401112](https://github.com/rsvalerio/ops/commit/2401112dc2e0b2ad16032312fd195efd5eeca47b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) use the shared mutex-serialised CwdGuard - ([0bf9e4a](https://github.com/rsvalerio/ops/commit/0bf9e4a21dacebf0b2ac49d0fa54d14c4919eb7a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) capture the origin-url warn through the shared harness - ([6a39cf0](https://github.com/rsvalerio/ops/commit/6a39cf0050b900b7a1f90b37b656bc8a42202594)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) re-export the shared CwdGuard instead of a weaker copy - ([96fd47f](https://github.com/rsvalerio/ops/commit/96fd47fdd854f24a5605003ef544e046f8e703aa)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 183 - ([052483c](https://github.com/rsvalerio/ops/commit/052483ce4475c962d34930403be52501aa8e1754)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 188 - ([5008ab3](https://github.com/rsvalerio/ops/commit/5008ab382014dc1ce1afe8029fe8e4a9cfe19591)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 185 - ([0b16e17](https://github.com/rsvalerio/ops/commit/0b16e17c388ebcc5be7554a67e035f618354ba9a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 186 - ([d3e6122](https://github.com/rsvalerio/ops/commit/d3e6122aa5a43369c1b28598a1f723ffbffac5ac)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 179 - ([479b6c4](https://github.com/rsvalerio/ops/commit/479b6c4412015052979d7c33a3afea12a5479919)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 187 - ([2d87834](https://github.com/rsvalerio/ops/commit/2d87834b7c42f6446609887c5078c69a1f45242f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 181 - ([1db9281](https://github.com/rsvalerio/ops/commit/1db92812ae410b9af02cecff562dcbda7ce08b52)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 184 - ([6843c50](https://github.com/rsvalerio/ops/commit/6843c509f1383bc7a70ca51e6252ff8b671d2351)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 182 - ([6dbbac0](https://github.com/rsvalerio/ops/commit/6dbbac0d9d6d1b3f4d7d917f19cfbda9b48f3f07)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 180 - ([a8288ca](https://github.com/rsvalerio/ops/commit/a8288ca32e46b321c16be0a22c15b5c5d4501135)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) triage waves 179-188 - ([35b65b9](https://github.com/rsvalerio/ops/commit/35b65b967ad5e82e0c0f70612f8490074c0fd5f9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)

- - -

## [v0.45.2](https://github.com/rsvalerio/ops/compare/a21aa06a3213053b807a6deeea2ae3d2c263406a..v0.45.2) - 2026-08-29
#### 🐛 Bug Fixes
- (**about**) size the about-card emoji column by measured display width - ([e555e04](https://github.com/rsvalerio/ops/commit/e555e04a25c4b45ff1795f7b4f41a32f68a9281c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) run alias hygiene and theme bounds on the real load path - ([bf8de5f](https://github.com/rsvalerio/ops/commit/bf8de5fea6de196e0cc89bc602a3e02a5ee202a9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) screen the exec env map for control characters and '=' - ([4fde825](https://github.com/rsvalerio/ops/commit/4fde825cb1545979cd650d399e66c726a7194785)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) stop a symlinked global config aborting the layered load - ([b471095](https://github.com/rsvalerio/ops/commit/b471095a17cc0f8d12f24a5652ebfe34c225a752)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) report walk errors in the summary line - ([9bcfde5](https://github.com/rsvalerio/ops/commit/9bcfde5bacacd931286cb6b213ace0032bdcf277)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**config-checkers**) fail the run when the discovery walk lost candidates - ([4124ca2](https://github.com/rsvalerio/ops/commit/4124ca2f4be6f340d255250d9e3e097ae9cf2d8b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**core**) open intermediate walk components O_PATH on Linux - ([fd9a870](https://github.com/rsvalerio/ops/commit/fd9a870d59a924d39f25c947452b3acd79966aa2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**core**) refuse symlinked components and non-regular files when opening manifests - ([2368767](https://github.com/rsvalerio/ops/commit/2368767737336fff851860e4811f8d92e4d87991)) - [@rsvalerio](https://github.com/rsvalerio)
- (**expand**) surface a non-UTF-8 TMPDIR and make the runner fallback fail closed - ([636f731](https://github.com/rsvalerio/ops/commit/636f73165e5d333c68e19016dcd14a1d7b8e45b5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) cap and sanitise the .git/HEAD read, honour header comments, Debug-format logged values - ([3180d2c](https://github.com/rsvalerio/ops/commit/3180d2c56270adf10068e8a56c263a6a49f22bcd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) gate single-colon schemes, bound host/owner/repo length, canonicalise host case - ([e014de0](https://github.com/rsvalerio/ops/commit/e014de0b4ef307ca25a8171a856b0e777fd643a0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) cap the gitdir back-reference read - ([7698db9](https://github.com/rsvalerio/ops/commit/7698db9d22d6e582b844eb455bc718299aca4d36)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**hook-common**) resolve external --separate-git-dir pointers - ([424fdce](https://github.com/rsvalerio/ops/commit/424fdced20783fcd7f77cb5ac4f8298c9bee3201)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**hook-common**) count every staged change kind, not just ACMR - ([03f26e1](https://github.com/rsvalerio/ops/commit/03f26e1b23aab099b65bdb4b7f3667dc8879c51f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) name the .ops.toml path and key when commands is not a table - ([1fa60bd](https://github.com/rsvalerio/ops/commit/1fa60bd6055745c16f16bc89b0d1f5e8f1ae5d5f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) escape attacker-influenced values in git_state logs - ([362f26e](https://github.com/rsvalerio/ops/commit/362f26e8b50e7a7d32a2a17e1708951b20e5c2fe)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) validate absolute gitdir pointers before resolving them - ([16d2bf4](https://github.com/rsvalerio/ops/commit/16d2bf43d70d806c68666e2afef9759843e362d2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) never leave a truncated hook at the hook path - ([a21aa06](https://github.com/rsvalerio/ops/commit/a21aa06a3213053b807a6deeea2ae3d2c263406a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**output**) keep buffer order in the error tail past the inline range cap - ([ae35e35](https://github.com/rsvalerio/ops/commit/ae35e355dd10d74c88d6f0f1e70375703051725a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-commit**) honour the bypass before probing for ops - ([9d3e532](https://github.com/rsvalerio/ops/commit/9d3e532a3585af9e97ae16a16a9672be014d0ffe)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-commit**) install a POSIX hook that finds ops and arms the preflight - ([48ddf89](https://github.com/rsvalerio/ops/commit/48ddf89569fcdc73c0abcd5c6d404a9512c857b8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**stack**) log a breadcrumb when the extension probe's read_dir fails - ([34e3025](https://github.com/rsvalerio/ops/commit/34e3025123c48f4700f9ef23594a52c96a0beb62)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text**) check the byte cap before validating UTF-8 - ([ee73535](https://github.com/rsvalerio/ops/commit/ee7353529baf9f4069b7f70109911a06e1d8bd0f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) record discovery walk errors in FixerReport - ([9dd2407](https://github.com/rsvalerio/ops/commit/9dd240746db2313411073b96e67b4bb7807b5a73)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**text-fixers**) pin git's locale when probing tracked files - ([6936ddc](https://github.com/rsvalerio/ops/commit/6936ddc8c69897e0ce7fb6e80781ef932b98ee11)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**text-fixers**) count a file whose rewrite fails once, not twice - ([6843e7c](https://github.com/rsvalerio/ops/commit/6843e7c385a1854f2a04e0e3283b300ad5416060)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**text-fixers**) rewrite files atomically and account for every candidate - ([50ddf42](https://github.com/rsvalerio/ops/commit/50ddf42c2b6e1436a598fd9e12f61832dafb1c59)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) stop fix_trailing inventing a newline after a bare CR - ([1a19e95](https://github.com/rsvalerio/ops/commit/1a19e957b437f0a5f0c677a9409c446e7a1cee25)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ui**) escape C1 controls and Unicode bidi overrides in sanitised output - ([4856170](https://github.com/rsvalerio/ops/commit/4856170c29aac08e635e70ad2685ad14275c12d9)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**config**) name the stack defaults in the first precedence layer - ([bd76813](https://github.com/rsvalerio/ops/commit/bd76813368f832e031ab132aad18cda00bd5f115)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**config**) state all five config layers and the OPS__ env prefix - ([c18c34b](https://github.com/rsvalerio/ops/commit/c18c34bdba9ec736827906635741a879b65e21b5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) correct the env-var prefix to OPS__* in the config layer list - ([5bfcd73](https://github.com/rsvalerio/ops/commit/5bfcd730e0f8ab9ca3daf28604daa7eff9aa779e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**git**) stop the git_info schema promising a normalized https remote_url - ([868cc14](https://github.com/rsvalerio/ops/commit/868cc14d5e83b4c6fa6f9c16f963090e228e5100)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) correct the skip-value contract on HookConfig::skip_env_var - ([4616e3e](https://github.com/rsvalerio/ops/commit/4616e3ef7fd0c8608b74b82b2290d6e08bbf1e36)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**config**) reset the global-config cache when the isolation guard drops - ([b5588c7](https://github.com/rsvalerio/ops/commit/b5588c7963737d80d3a66ad8cc9ede4c7b8b3c53)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**config**) drive the composite memo-hit depth re-check directly - ([e95ef46](https://github.com/rsvalerio/ops/commit/e95ef468c6b508a0cae749df2f33affaa6c56980)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**config-checkers**) pin the symlink guard at its new discovery layer - ([c827fca](https://github.com/rsvalerio/ops/commit/c827fca70cf51eac5d4e19a66a03d6ac3e759974)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) reset the global-config resolver cache after the validate tests - ([b088419](https://github.com/rsvalerio/ops/commit/b0884195a9a760a3b246b3ecfbd3046ea98bafc8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**hook-common**) skip the unwritable-hooks-dir test under root - ([c0674c9](https://github.com/rsvalerio/ops/commit/c0674c9ac7979fef378b92c31aa7911abb7eabfe)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**hook-common**) add a CwdGuard so hook crates can test cwd-reading entry points - ([0455901](https://github.com/rsvalerio/ops/commit/0455901841fa9e877444f00a5ab09149d8765fff)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) pin the should_skip truthy/falsy env matrix - ([6dc0a72](https://github.com/rsvalerio/ops/commit/6dc0a72d238b0b180ec5246eae56839f1f455438)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-commit**) serialize every git-spawning has_staged_files test - ([820a8e4](https://github.com/rsvalerio/ops/commit/820a8e41e9c8218c136bde9926fdbc8d37106e8a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**table**) count the shared TTY probe at its call site so the memoisation test can fail - ([9fc07a0](https://github.com/rsvalerio/ops/commit/9fc07a08ca8d698a8d382e1f2e3cba6f2fed2827)) - [@rsvalerio](https://github.com/rsvalerio)
- (**text-fixers**) guard the downgrade fixture on git being available - ([9eabbb0](https://github.com/rsvalerio/ops/commit/9eabbb06aa641d1668c6e6211b0288b9c1718ca7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**text-fixers**) guard the not-a-repository fixture on git being present - ([16a31fb](https://github.com/rsvalerio/ops/commit/16a31fb4f402ea700c5f0e623ae39bb1d878b252)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🔧 Build System
- (**deps**) inherit config and strum from workspace.dependencies - ([2cadb4f](https://github.com/rsvalerio/ops/commit/2cadb4fa2a0e614b01eda87b6390147b55c9e8e0)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) record the .ops.toml symlink symptom on TASK-2038 - ([fcbbefa](https://github.com/rsvalerio/ops/commit/fcbbefafc4f3ed51cd367da0d961767bad12b1dc)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close TASK-2037 and record TASK-2035 verification - ([4fcefcc](https://github.com/rsvalerio/ops/commit/4fcefcc8fa0ad9c308da6ac16f1c3cc2052cf172)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) record TASK-2037 non-reproduction on the quiesced branch - ([a112219](https://github.com/rsvalerio/ops/commit/a11221905bd0b78d54749c394e407312ac534ba3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 150 - ([9cc9844](https://github.com/rsvalerio/ops/commit/9cc98447401aaee24680dacebc042ac93a6f6375)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 149 - ([3c4174f](https://github.com/rsvalerio/ops/commit/3c4174fc1bdf2c59c4b4df47b6ae9565569fc55f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 177 - ([f154830](https://github.com/rsvalerio/ops/commit/f15483073269a34a2af12a1aed2d9e24f5135f09)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 173 - ([6eed4e3](https://github.com/rsvalerio/ops/commit/6eed4e3c91de5d97ccb6e89f4fddac9343af2c8e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 175 - ([73af3be](https://github.com/rsvalerio/ops/commit/73af3befae3a7247b5f3cbc758e55868919bf5e2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 174 - ([ff4e364](https://github.com/rsvalerio/ops/commit/ff4e364e5929d72adbd5341d44e71db487589727)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.45.1](https://github.com/rsvalerio/ops/compare/7c85c9941eeef79a57b251a22c35be4d0df4b3e5..v0.45.1) - 2026-08-29
#### 🐛 Bug Fixes
- (**about**) return an empty string from truncate_to_width at zero width - ([cc8464d](https://github.com/rsvalerio/ops/commit/cc8464da22ab08ea5f9ecd8e3402f8f1a87ad876)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about**) name the provider, target type and field path on payload errors - ([bb7fcdf](https://github.com/rsvalerio/ops/commit/bb7fcdf310b7c07a056eb321591bc75f623aea86)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) reject absolute workspace members and split resolve_member_globs - ([5f36374](https://github.com/rsvalerio/ops/commit/5f3637487bc4fe24a9cd5e1a1552b346233f1540)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) truncate by grapheme cluster instead of summing char widths - ([b2ead19](https://github.com/rsvalerio/ops/commit/b2ead19fb13a3bce3c475c088a33dd6202670ece)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-terraform**) count symlinked module directories - ([0601127](https://github.com/rsvalerio/ops/commit/06011277565d5080c10a759bf721fcde863d7d51)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-terraform**) track HCL braces and comments per token, not per line - ([7cb8373](https://github.com/rsvalerio/ops/commit/7cb83734b2eb18eb81c0aa3f911c74b227bd436f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) close JSON5 line comments at CR and U+2028/9 - ([4ca6619](https://github.com/rsvalerio/ops/commit/4ca6619485f9fafccb7cc78de75fa126f5f7fc26)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) bound untrusted input and cap the read itself - ([f1512ea](https://github.com/rsvalerio/ops/commit/f1512eaf6c45253b7c104e949c08c04b13ff5ac7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) reject an untrusted pre-existing ingest dir on every platform - ([5abb675](https://github.com/rsvalerio/ops/commit/5abb675d80b69513aa6bf1a45aaab9735f738ccd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**duckdb**) refuse symlinked and in-memory ingest directories - ([627190f](https://github.com/rsvalerio/ops/commit/627190f2e81f1e977ce674d88b62c36112e6c949)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) make sql::validation crate-private and walk past nested DbError - ([c641ac5](https://github.com/rsvalerio/ops/commit/c641ac5a073bd7559c2fc4c8190146eff04b44a6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) gate load_with_sidecar DDL behind validated SQL newtypes - ([6c97245](https://github.com/rsvalerio/ops/commit/6c9724598910e797d7fb5588bc2dc483480e7158)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) call CreateTableSql::as_str in the payload-cap ceiling test - ([23c1db3](https://github.com/rsvalerio/ops/commit/23c1db3026cb1a546157da9b9c532da0b36f998b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) bound OPS_METADATA_MAX_BYTES and pin the cap-guard SQL cost - ([115ddbb](https://github.com/rsvalerio/ops/commit/115ddbba26737e3ddc4a26a5026a1f608481724d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) reject a non-singleton metadata_raw and name every ingest path - ([72b8fb7](https://github.com/rsvalerio/ops/commit/72b8fb7e67e3495999e7cda19dcc0a3d278f3b04)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tfplan**) strip bidi and zero-width characters from table cells - ([7349661](https://github.com/rsvalerio/ops/commit/73496615ec15f8f6e9d2a91772947f5c59705a6d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**tfplan**) harden a partial plan artifact before reading the exit status - ([472d6f0](https://github.com/rsvalerio/ops/commit/472d6f044517ca86ac3dd986bb47964529147663)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**tfplan**) clean up plan artifacts on every path and bound the terraform ingress - ([bec482a](https://github.com/rsvalerio/ops/commit/bec482ae4727aaf3814f9e50813825dc248753b3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tfplan**) sanitise plan text and stop unreadable outputs rendering as no-op - ([5c394d5](https://github.com/rsvalerio/ops/commit/5c394d5dd8289538a308dc777c457c7fcdffec2c)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**about**) bound the manifest cache victim queue below the eviction cap - ([80a9822](https://github.com/rsvalerio/ops/commit/80a98221b0760179d0c6f2c65f8af606d4491140)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**config-checkers**) correct the stale accept/reject claim in the yaml header - ([4813b0e](https://github.com/rsvalerio/ops/commit/4813b0e33a82b2b9e4ddacd8051190b1cdb1a954)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) reattach the scanner doc and drop private doc links - ([303e57f](https://github.com/rsvalerio/ops/commit/303e57f750c9e90667f4dc76f6960d84f253d1bb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config-checkers**) state that the YAML expansion budget is stream-wide - ([eda4e7d](https://github.com/rsvalerio/ops/commit/eda4e7d120d7e9d75bedcbf95da1cd88d748e74f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🧪 Testing
- (**about**) drive every run_about_* entry point through a shared subpage context - ([9944831](https://github.com/rsvalerio/ops/commit/99448311a9ec9a519dc8550e77d5fe41a90fae4a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) match on a reference to err in the wiring assertion - ([0b3da31](https://github.com/rsvalerio/ops/commit/0b3da31b3d00a8b846023827340ead7a93e22516)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**metadata**) replace provider assertions that cannot fail - ([7a02c42](https://github.com/rsvalerio/ops/commit/7a02c42cbea21d74e71d0620444020984a770644)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**about-terraform**) drop unused anyhow and ops-git, add ops-about test-support - ([7c85c99](https://github.com/rsvalerio/ops/commit/7c85c9941eeef79a57b251a22c35be4d0df4b3e5)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**metadata**) remove the unconsumed typed accessor layer - ([b4b5105](https://github.com/rsvalerio/ops/commit/b4b51053ed638a4f702bd7dca3162e2f0b2e9958)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close code-review wave 172 - ([5ea65bc](https://github.com/rsvalerio/ops/commit/5ea65bcf4ecbd0e0c6479be9c5078f9010827451)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 170 - ([fb981db](https://github.com/rsvalerio/ops/commit/fb981dbc3cefb5f26503442c6aff1418588bc542)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 165 - ([19dd7da](https://github.com/rsvalerio/ops/commit/19dd7dafff066a5077417e85726ee7c71a608f0e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 169 - ([7d1c0f8](https://github.com/rsvalerio/ops/commit/7d1c0f8b6e4833b4c75588eb6502b65746f744c1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 168 - ([ec11002](https://github.com/rsvalerio/ops/commit/ec11002821ea3cf02c67a6748403c73892fa062b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 167 - ([136939b](https://github.com/rsvalerio/ops/commit/136939bad4598fa5820a1eb36145f81bf2c621f9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) drop blanket lint allows, fix stale docs, test public entry points - ([a4f024a](https://github.com/rsvalerio/ops/commit/a4f024a630c4375ddebbfab4e1eed3b3ca2cce2b)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.45.0](https://github.com/rsvalerio/ops/compare/115b413bc26f89fdb1866f309e66d20c8b6f315b..v0.45.0) - 2026-08-29
#### 🚀 Features
- (**cli**) cancel the run on SIGTERM/SIGINT instead of orphaning children - ([57ea02b](https://github.com/rsvalerio/ops/commit/57ea02b3e6a5512923c6e31f57f49ea39aa71d73)) - [@rsvalerio](https://github.com/rsvalerio)
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**extension**) close the framework's bypassable API surfaces - ([9d606cc](https://github.com/rsvalerio/ops/commit/9d606cc950fef9b0d5736e8a92221b533bf3f329)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about**) contain glob members in the workspace and quote untrusted log fields - ([903ad72](https://github.com/rsvalerio/ops/commit/903ad722f187edff5f251e65f9757124fa401a51)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**about-python**) degrade per field and drop non-http(s) manifest URLs - ([023b33b](https://github.com/rsvalerio/ops/commit/023b33bdcb264ad1f2821c02db611f593ed4af0a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) make an omitted package field absent instead of empty - ([636a89a](https://github.com/rsvalerio/ops/commit/636a89aed8fbaf71fd9f0c42bc1a31df38902b40)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) detect [workspace] headers with comments or quoted keys - ([940504e](https://github.com/rsvalerio/ops/commit/940504e3797aafeff09e3838ece883502e011faf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-update**) parse Downgrading lines and stop publishing unvalidated fields - ([b9f5195](https://github.com/rsvalerio/ops/commit/b9f5195c7b9739cbf00d052edd8168493acea61b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) compile the signal-number constants for unix only - ([87fdab6](https://github.com/rsvalerio/ops/commit/87fdab679c6e53201f5996e6fa3da6a290c1a78b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**cli**) derive help's value-taking global flags from Cli instead of transcribing them - ([e06fb0f](https://github.com/rsvalerio/ops/commit/e06fb0f569eeb36a543d16b401351d6f8323cab4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) gate prompts on the stream inquire uses and share one cancel path - ([cc37791](https://github.com/rsvalerio/ops/commit/cc37791948adf019a73b1283606941d3b1270b7c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) pin the winner of a compiled-in extension config_name collision - ([5868af1](https://github.com/rsvalerio/ops/commit/5868af1a369069d960cd956f0c71cfdbca033b8d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) count diagnostic envelopes before decoding their fields - ([22dcf3d](https://github.com/rsvalerio/ops/commit/22dcf3db4a440faf3c3bd3375275122b5068fa68)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**deps**) close the remaining cargo-upgrade fail-open and truncation paths - ([8c2aeb9](https://github.com/rsvalerio/ops/commit/8c2aeb9093e8760eb0d22c10147a53c58fb17b93)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) fail closed when cargo-deny diagnostics largely fail to decode - ([f0d90ef](https://github.com/rsvalerio/ops/commit/f0d90ef8f92c5db2482d54c738413f0105bcb1d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python-about**) Debug-format normalized_key in the URL collision warn - ([25b3bc0](https://github.com/rsvalerio/ops/commit/25b3bc0c66e2da2c88a875f684f33878fee46f76)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**runner**) re-check group liveness before the SIGKILL escalation - ([d906ed2](https://github.com/rsvalerio/ops/commit/d906ed2a275c3d6c6544412947c5bbc73cb4786f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**runner**) fail closed when a Deny-policy cwd cannot be canonicalized - ([92c4823](https://github.com/rsvalerio/ops/commit/92c48239fe8f620424e713fe2cdd7e9dfc016e95)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) debug-format the .ops.toml env key in the SEC-002 warning - ([5ae589a](https://github.com/rsvalerio/ops/commit/5ae589aff4c8ae39663b5dd52bbc3f2a2de12531)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) observe a panicked task while a sibling floods output - ([694e14e](https://github.com/rsvalerio/ops/commit/694e14e5de73df194425f8d6d08a64b69c381d70)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) own the captured child's process tree and deny it stdin - ([92cfcd5](https://github.com/rsvalerio/ops/commit/92cfcd523e9f04f58bad6f96777d06f8bf8319fc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-about**) treat a partial-segment members glob as unsupported - ([27cd2f4](https://github.com/rsvalerio/ops/commit/27cd2f47deec7421b4683c35866a011ff895c277)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**sec**) bound each trivy scan and refuse to report success when no scan ran - ([f5daaa8](https://github.com/rsvalerio/ops/commit/f5daaa82486389bd7ca2ae93dc333a67e417a0a2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) sanitise report title, row label and row result - ([311886c](https://github.com/rsvalerio/ops/commit/311886cc640214a8fab2019edaa26c4a250e862c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**theme**) clamp the border title and pad flat report details - ([24721f3](https://github.com/rsvalerio/ops/commit/24721f3a15bf037b325d0d01ab0ecf037ebdc9de)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**theme**) clamp rendered lines to their column budget - ([89938e6](https://github.com/rsvalerio/ops/commit/89938e656554beaa1111f190ef88d8d6b9e586c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) sanitise subprocess stderr before rendering it - ([8e9ca34](https://github.com/rsvalerio/ops/commit/8e9ca34aafb741681208364788dbd0c86b733459)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) strip 8-bit C1 introducers and bare control bytes - ([4a18a97](https://github.com/rsvalerio/ops/commit/4a18a979efbc9125a665df0a957f1db4dee9fe0d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) gate colour on stderr alone, not stdout or stderr - ([277e583](https://github.com/rsvalerio/ops/commit/277e583b91efebd536c1b9a0cb6f0d84ae1e9328)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**about**) bound the rust about caches' victim queues below the cap - ([b6cf657](https://github.com/rsvalerio/ops/commit/b6cf65777a5b41cb708822676e2f6c091adaf70b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**runner**) buffer tap-file writes and flush them at RunFinished - ([819e0a9](https://github.com/rsvalerio/ops/commit/819e0a90aa5518bcfc47e9cc44c7949fb21218f8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) stop the stderr tail ring pinning each step's capture buffer - ([73e9c45](https://github.com/rsvalerio/ops/commit/73e9c45df97e07e26c597558bfd0805c71891dd6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**runner**) state the real capture-retention bound for a plan - ([c8c72b6](https://github.com/rsvalerio/ops/commit/c8c72b65f8276a556f1b0fd489d6b3613a0daefa)) - [@rsvalerio](https://github.com/rsvalerio)
- correct ownership and construction advice on two public APIs - ([13f2f2d](https://github.com/rsvalerio/ops/commit/13f2f2d2b130e9b64ff649fb55e516192055fdf1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🧪 Testing
- (**about**) share the warn-capture harness and the dispatcher pin - ([ad55b09](https://github.com/rsvalerio/ops/commit/ad55b096c05998cbbddd1ee20a2990f1ef20c69d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) cover RustDepsProvider and the identity metrics module - ([08ec3f7](https://github.com/rsvalerio/ops/commit/08ec3f7c87c3ec761747cf7777ee69f41d273021)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) assert with_root actually reaches the registered provider - ([f36806f](https://github.com/rsvalerio/ops/commit/f36806f7df440a6b84ba733bd1780ffb8c1312e5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) serialise the two run_until_signal tests - ([4044bba](https://github.com/rsvalerio/ops/commit/4044bba4acc455d06863acd49231a486163013f9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**cli**) cover the pre-commit exit-code contract as spawned commands - ([b2d1a59](https://github.com/rsvalerio/ops/commit/b2d1a59836fa5b842f0e5f266ee0f4c6bccfa99e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) restore env vars through an RAII guard and run the lifecycle test by default - ([cbbe721](https://github.com/rsvalerio/ops/commit/cbbe721c06a05d87e2acc4c58f9fb2d3b70d2741)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) cover the deps command path and stop tests leaking global state - ([a3fad0c](https://github.com/rsvalerio/ops/commit/a3fad0ce912d78b4f162ce0ee5d8256e2bcaa119)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) cover the factory arms, the registries and error rendering - ([c35f544](https://github.com/rsvalerio/ops/commit/c35f544ae38eb1d5c2ae828f319de34094015ef0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) outlive the drain timeout in the grandchild pipe test - ([f152ba8](https://github.com/rsvalerio/ops/commit/f152ba875c71d5620818075fbc722fa5f510270b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) assert the raw payloads are gone, not that no ESC exists - ([fa1a0b3](https://github.com/rsvalerio/ops/commit/fa1a0b3818ef5600301a3578c79f3a2230ac7924)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) pin line width, truncation and error-block colour - ([23a4dc2](https://github.com/rsvalerio/ops/commit/23a4dc20ded04bf1b5122be700d334b1426a42f7)) - [@rsvalerio](https://github.com/rsvalerio)
- stop two assertions passing for the wrong reason - ([1bac837](https://github.com/rsvalerio/ops/commit/1bac8379c8c8a382d0b9614d91f055b8e0be801e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🔧 Build System
- (**about-python**) drop unused anyhow and ops-git deps - ([892264d](https://github.com/rsvalerio/ops/commit/892264dc8b4f7a161ef938dc0d69ca6bb1407229)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) inherit bitflags from the workspace dependency table - ([115b413](https://github.com/rsvalerio/ops/commit/115b413bc26f89fdb1866f309e66d20c8b6f315b)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) centralise the control-char and URL-scheme guards - ([be24389](https://github.com/rsvalerio/ops/commit/be2438946c4226048e3b73b63967d4e6c3ec868e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) resolve members against the workspace root, not the cwd - ([2dd9ad9](https://github.com/rsvalerio/ops/commit/2dd9ad9f8cc280aceed5b448ca71b81ac055e676)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) read Context through accessors and acknowledge register - ([cb25fd3](https://github.com/rsvalerio/ops/commit/cb25fd36fe4ffd18bc5520cf8acd9c6e02f4d304)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) file TASK-2040 for glob workspace.exclude entries - ([32545de](https://github.com/rsvalerio/ops/commit/32545de0c0ef1821d37863813efa95ebf20effad)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close code-review wave 163 - ([0642cb9](https://github.com/rsvalerio/ops/commit/0642cb9eaa0775bea274c99248d3715cdac15d33)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 161 - ([1a57baa](https://github.com/rsvalerio/ops/commit/1a57baa628a8c9f510c0f5792ca8dba704e75ef0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 159 - ([71368f1](https://github.com/rsvalerio/ops/commit/71368f12ce8567ebc8abd407a99722a98bd035d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 160 - ([2849fce](https://github.com/rsvalerio/ops/commit/2849fce0b05a494919317c6aebd5af84338dff3c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 158 - ([99fba2a](https://github.com/rsvalerio/ops/commit/99fba2af6e23c064e3ba02370142d17faebdf7b7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 152 - ([fa99824](https://github.com/rsvalerio/ops/commit/fa99824de26823e7dd16757cd0853012c811107f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 148 - ([daf47c5](https://github.com/rsvalerio/ops/commit/daf47c5cb45e7f281e5fe8e26383b118b321a9a3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 153 - ([85fd2c5](https://github.com/rsvalerio/ops/commit/85fd2c5b2ab0219e216fd343d94ab285b58fc789)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 151 - ([dd744ac](https://github.com/rsvalerio/ops/commit/dd744acc883a71cbcce190ec459c94b46057c573)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.44.0](https://github.com/rsvalerio/ops/compare/0fc0f4ddc5720e0f334d4014bc55b3c4776c736c..v0.44.0) - 2026-08-28
#### 🚀 Features
- (**run-before-push**) gate the hook on git's ref-update stream - ([07e4d33](https://github.com/rsvalerio/ops/commit/07e4d33be4ea3898f6f2f4ce1d19599d9e33fed4)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about-go**) reject go.work use directives with embedded parent-dir segments - ([f29b1a8](https://github.com/rsvalerio/ops/commit/f29b1a8164f724bdac9e0030140101265544c6f4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-go**) parse quoted, tab-separated and block-form directives - ([fec0277](https://github.com/rsvalerio/ops/commit/fec02774fe251c03ebcb606452b4685e4550a0b6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-go**) tokenize modfile lines and share the traversal guard - ([5ede2e6](https://github.com/rsvalerio/ops/commit/5ede2e6f4f8de6166b4f5bc526d1763ff85eb210)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) scope gradle description to depth 0 and share the escape-aware quote scan - ([95913a9](https://github.com/rsvalerio/ops/commit/95913a940b3b1ccf6925b54283f9791b112d489d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) stop single-line POM containers leaking into top-level fields - ([5063c44](https://github.com/rsvalerio/ops/commit/5063c4498c347a49b1a3c163b5668b9efe9fb29a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) drop blank workspace globs and strip YAML comments by char - ([71d1da2](https://github.com/rsvalerio/ops/commit/71d1da2d5bc8be61127f3af312504231eb5ac73b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) reject repository URLs outside the http(s) allowlist - ([850cf8c](https://github.com/rsvalerio/ops/commit/850cf8c03b0c6f1f77319b34b886bfe05b7cf21e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) validate provider input and harden id allocation - ([fa67e96](https://github.com/rsvalerio/ops/commit/fa67e96c0f6503dab918caa7274617bf12c40f9c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks-rust**) resolve a review target for every supported project shape - ([ac6f363](https://github.com/rsvalerio/ops/commit/ac6f363939be562e79e1f9888d2323324bbd32e2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java**) stop a single-line <developers> block hijacking the project name - ([0feb21f](https://github.com/rsvalerio/ops/commit/0feb21f7cdf3abc05b4e00fba0a71fd015513d47)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**rust-loc**) bound the streaming fallback by the reader, not the line - ([77c1af9](https://github.com/rsvalerio/ops/commit/77c1af9385ce4ff04b12e4627c3afb56d5bb0095)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**rust-loc**) bound scan recursion and file size, and walk in parallel - ([5228f63](https://github.com/rsvalerio/ops/commit/5228f631c11507874730c48b857c6944eb9903c7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) COALESCE coverage_summary counts so an empty table yields 0 - ([5908d2c](https://github.com/rsvalerio/ops/commit/5908d2c9f497a0efd61998f488ee41f70a21d05d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) bound the source scan and anchor its exclusions to the root - ([bf3535d](https://github.com/rsvalerio/ops/commit/bf3535d3bfe4f87ded3e88e88026f249d0a46e6e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**clippy**) refresh the site-local allow census after the drain - ([49aef12](https://github.com/rsvalerio/ops/commit/49aef12d34ad26f214bee4a12752eb0b5f4ab8b5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**readme**) document the hook skip environment variables - ([5077d82](https://github.com/rsvalerio/ops/commit/5077d821ef652f5374b5bd5773ec1332475261d2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**about**) add a shared warn-counting tracing harness - ([3b3ed0e](https://github.com/rsvalerio/ops/commit/3b3ed0e1f0ad3c44151b1cda815eff88021abd8e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) add a shared write_file fixture helper to test_support - ([b75d82b](https://github.com/rsvalerio/ops/commit/b75d82bb6adb4272ebe1033b59822ee59e56e37a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) assert the exact directory-name fallback and pin the new parser invariants - ([22107ea](https://github.com/rsvalerio/ops/commit/22107eac5d239f7224240e80374136231a90a964)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-node**) use the shared write_file fixture helper - ([a3af5c8](https://github.com/rsvalerio/ops/commit/a3af5c822fbfb4c4d2cf19bc9238465f8373e311)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) split tests.rs into src/tests/ by concern - ([ae7dace](https://github.com/rsvalerio/ops/commit/ae7dace14b4c3479e4dd094ce36becd6b6d81432)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) pin that unsupported files do not consume the file cap - ([b0574c8](https://github.com/rsvalerio/ops/commit/b0574c8449de9fcd9511c4c177b999600e09d790)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**tokei**) replace live workspace scans with a canned fixture - ([10a911d](https://github.com/rsvalerio/ops/commit/10a911d152bc2e117e9a37c15a87468d0316b866)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**about-go**) drop the unused anyhow and ops-git dependencies - ([827757c](https://github.com/rsvalerio/ops/commit/827757c56b1bf8a42a339877a112ecf447a24b95)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) depend on chrono for calendar arithmetic - ([289f4fd](https://github.com/rsvalerio/ops/commit/289f4fd869ba1ec13c42aa9288488f4ad143b45c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks-rust**) add tracing-capture and serial test dependencies - ([9b61c34](https://github.com/rsvalerio/ops/commit/9b61c342309e470942f3e6846c73f4fd4e0ac1f6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about-go**) consume go_mod::GoMod directly - ([8c74430](https://github.com/rsvalerio/ops/commit/8c74430b242908bc7148add0a905fd07a9d4df06)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) re-export the crate-manifest reader and member-path guard - ([1b48a8a](https://github.com/rsvalerio/ops/commit/1b48a8a9ac84f688645c280b98c01328efd1b3d3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) name the soft-fail predicate and inject the cargo runner - ([222e1eb](https://github.com/rsvalerio/ops/commit/222e1eb090fa1e97a8663ae4afac0726cf1e0db2)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**about-java**) drop unused deps and the dead cast-lint allows - ([26edee4](https://github.com/rsvalerio/ops/commit/26edee4dfaede42b35ed5107df32b986d9d19a77)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 164 - ([3cc1921](https://github.com/rsvalerio/ops/commit/3cc1921c1b91dbb2be59c790e73589cf229e45d0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 178 - ([bf36283](https://github.com/rsvalerio/ops/commit/bf3628395ae15932e026772a7ef41ec3157ce7d1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 171 - ([f87d09c](https://github.com/rsvalerio/ops/commit/f87d09c1a3d69b52fe51d14a023f29ba83644701)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 166 - ([5e53d0d](https://github.com/rsvalerio/ops/commit/5e53d0d68b56d03c8f99e642fe18119c499f481b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 156 - ([826c291](https://github.com/rsvalerio/ops/commit/826c291a811c8a8b4394754da90094938a65cc16)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 155 - ([2e51c21](https://github.com/rsvalerio/ops/commit/2e51c21c8a6b12e0a4ee7f6365969320589ecea5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 157 - ([73628b7](https://github.com/rsvalerio/ops/commit/73628b74858a680488a501657ec137ad1fe3b2f9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 162 - ([bf9c1bb](https://github.com/rsvalerio/ops/commit/bf9c1bb186d6b5ae75614ff819fa5cdf952426e4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 176 - ([56dc563](https://github.com/rsvalerio/ops/commit/56dc56376a43c3782f2233da9796d050fd982230)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close code-review wave 154 - ([504b87d](https://github.com/rsvalerio/ops/commit/504b87d4b63899f03d0e428ba8971771745b6ab0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage 262 findings into waves 148-178 - ([2bc1a54](https://github.com/rsvalerio/ops/commit/2bc1a543cf63829b7c1250a7798366043d8231da)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**coderabbit**) skip reviewing the .backlog directory - ([480f6b9](https://github.com/rsvalerio/ops/commit/480f6b9d512ef7590f665d37bb95db7a9ce1d22e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**test-coverage**) drop three dead cast allows and give unwrap_used a reason - ([c22214b](https://github.com/rsvalerio/ops/commit/c22214bb3fb940bd3abd9dd52a7edda64c0f3fee)) - [@rsvalerio](https://github.com/rsvalerio)
- save backlog tasks - ([d13dca5](https://github.com/rsvalerio/ops/commit/d13dca5f337e4324ddb3076580dab786fb25aff4)) - [@rsvalerio](https://github.com/rsvalerio)
- save backlog tasks - ([0fc0f4d](https://github.com/rsvalerio/ops/commit/0fc0f4ddc5720e0f334d4014bc55b3c4776c736c)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.43.1](https://github.com/rsvalerio/ops/compare/78b62d1125f328dc92fe36ddd94939b60165cbca..v0.43.1) - 2026-08-27
#### 🐛 Bug Fixes
- (**about**) pin in-flight cache entries and reject partial-segment globs - ([fcdf5c2](https://github.com/rsvalerio/ops/commit/fcdf5c256948f4c708cba0c8449fb093bc40b7eb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**lints**) keep the panic fixes const-callable and if-let-free - ([109fb04](https://github.com/rsvalerio/ops/commit/109fb04ee0076fe8b4660d63716e3f663c0c4954)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 📚 Documentation
- (**clippy**) point the temporary-allow example at a live entry - ([9c07a01](https://github.com/rsvalerio/ops/commit/9c07a019fff9485d0679b1e8ecb57627b43cdeb6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**clippy**) explain the CLI integration test expect allow - ([530e4ce](https://github.com/rsvalerio/ops/commit/530e4ce6f560fb303258e417e1211759e0b5ca49)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**clippy**) give doc comments a one-line summary paragraph - ([3860e21](https://github.com/rsvalerio/ops/commit/3860e21046087f44748c435b1915adfc10138b4a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**clippy**) deny expect_used, unreachable and panic_in_result_fn - ([7a7e1f3](https://github.com/rsvalerio/ops/commit/7a7e1f3be783b8dfd77a85aa3517e011ddb862a6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**clippy**) deny arithmetic_side_effects and as_conversions workspace-wide - ([da28b99](https://github.com/rsvalerio/ops/commit/da28b9949cfb3145e6eb4a950a24794107d24675)) - [@rsvalerio](https://github.com/rsvalerio)
- (**clippy**) deny indexing_slicing and string_slice workspace-wide - ([b5aee7a](https://github.com/rsvalerio/ops/commit/b5aee7ae8a77c422f36e71397ce08ef798aa153e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**clippy**) deny significant_drop_tightening workspace-wide - ([9c0c729](https://github.com/rsvalerio/ops/commit/9c0c7290d9401412df7b73801b3bd8a661dbada9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**lints**) enforce redundant_pub_crate, missing_const_for_fn and use_self - ([fc153c6](https://github.com/rsvalerio/ops/commit/fc153c6e22795132400482e101350837d5c7fa3b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**lints**) drop 15 lints from the temporary-allow block - ([11e29d2](https://github.com/rsvalerio/ops/commit/11e29d258c8e297e063cef4ba142e377e38be022)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🚜 Refactoring
- (**about**) drop the option_if_let_else allow via a named recovery helper - ([90db7fc](https://github.com/rsvalerio/ops/commit/90db7fc265b7f57b8e087d3238d10c88027b43ea)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**clippy**) make integer arithmetic and casts total in the extensions - ([b033e8c](https://github.com/rsvalerio/ops/commit/b033e8c68ed585fb048512df2c47b80a52512dfc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**clippy**) make integer arithmetic and casts total in the core crates - ([5eff373](https://github.com/rsvalerio/ops/commit/5eff373ce20406c44fd3ef735c59f516d45c5f0b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**clippy**) enforce option_if_let_else workspace-wide - ([b843254](https://github.com/rsvalerio/ops/commit/b843254d96e9b08ea87607317eff11e99f1c1deb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core,runner,cli**) remove panicking index and str slicing - ([b5d822b](https://github.com/rsvalerio/ops/commit/b5d822b3a389f0095c74b7cbd36397d3ec225d7d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**extensions**) remove panicking index and str slicing - ([c251f0c](https://github.com/rsvalerio/ops/commit/c251f0c9ef45b105c8af4fc2eb8186e8bc504f9d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**lints**) declare items with pub, const fn and Self - ([f2e9c78](https://github.com/rsvalerio/ops/commit/f2e9c78f08cbc6b698349f64fe5876ffad462684)) - [@rsvalerio](https://github.com/rsvalerio)
- (**lints**) clear the small-count clippy tail - ([f308fbf](https://github.com/rsvalerio/ops/commit/f308fbf5295154ec338dd59cc32fb81083c4bd14)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**lints**) remove or justify every production expect() call - ([3d45015](https://github.com/rsvalerio/ops/commit/3d45015dd64635d72c17523b4dc03f69c17df91d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**locks**) release mutex guards at their last use - ([ea459d5](https://github.com/rsvalerio/ops/commit/ea459d56605cff444d5f1997bdc7474e1ceb42bd)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-1691 - ([752f446](https://github.com/rsvalerio/ops/commit/752f446cd23b67096f2501295fbcdd922c3a9bde)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close code-review wave 142 (TASK-1684) with TASK-1671 and TASK-1674 - ([6b19dc2](https://github.com/rsvalerio/ops/commit/6b19dc244636747c447c6ff95c43dd430512aebb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave141 (TASK-1683) with TASK-1672 and TASK-1673 - ([fdf184d](https://github.com/rsvalerio/ops/commit/fdf184d5a10cce160d646bc7dbed5225c468df4d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close wave144 (TASK-1686) with TASK-1676, TASK-1677 and TASK-1678 - ([0c01483](https://github.com/rsvalerio/ops/commit/0c014835dc8fba4ff4997489137ad1e3968ef816)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close wave143 (TASK-1685) with TASK-1675 and TASK-1682 - ([9a1a69a](https://github.com/rsvalerio/ops/commit/9a1a69a90a0a71905b97cdb9333db78acac6f250)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close wave145 (TASK-1687) and TASK-1680 - ([3d429d4](https://github.com/rsvalerio/ops/commit/3d429d411ee02ca9c263e31db04380e1ade33a5d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close wave147 (TASK-1689) and TASK-1681 - ([0ec4681](https://github.com/rsvalerio/ops/commit/0ec4681d127001d967686d3dafec5bd2b6a08a9f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**backlog**) close wave146 (TASK-1688) and TASK-1679 - ([734347d](https://github.com/rsvalerio/ops/commit/734347d4159afb353dcffc947b430666f0addd68)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage waves 141-147 into To Do - ([78b62d1](https://github.com/rsvalerio/ops/commit/78b62d1125f328dc92fe36ddd94939b60165cbca)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 🎨 Styling
- (**clippy**) rustfmt the rebased conflict resolutions - ([b9a199e](https://github.com/rsvalerio/ops/commit/b9a199e75c0c1f237a44c5ca7474dc52f4070260)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) rustfmt the rebased line-scan condition - ([3b43761](https://github.com/rsvalerio/ops/commit/3b437610ce332e4d1e79d9b58d221a31ca2e76a9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)

- - -

## [v0.43.0](https://github.com/rsvalerio/ops/compare/d64661547d9e54fe1af1f1e8fc56094510a50aaf..v0.43.0) - 2026-08-26
#### 🚀 Features
- (**cli**) wire the create-review-tasks subcommand - ([3625b59](https://github.com/rsvalerio/ops/commit/3625b59ab479eaf9fc9c49368a7dceab01905469)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks**) add the backlog review-request task engine - ([24a3e6b](https://github.com/rsvalerio/ops/commit/24a3e6b1725e32dda8a46c1769d909453180f7d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**create-review-tasks-rust**) provide cargo workspace members as review targets - ([c937668](https://github.com/rsvalerio/ops/commit/c937668aa25dd21b2806432738ce3757510f75dd)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**create-review-tasks**) re-check the id claim after reserving the main task - ([16bd3c1](https://github.com/rsvalerio/ops/commit/16bd3c18081f77b44ae99e78dee588b6814f6bee)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
- (**create-review-tasks**) make task-set creation collision- and failure-safe - ([0261793](https://github.com/rsvalerio/ops/commit/026179344bcb831071b04359455fd1cdb8c42e1e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context)
#### 📚 Documentation
- (**clippy**) document the deny levels and the temporary-allow block - ([3b8fe31](https://github.com/rsvalerio/ops/commit/3b8fe31c106d29a646a11ffefcaa46ab91c0f926)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**lints**) enable clippy pedantic and nursery at deny - ([d646615](https://github.com/rsvalerio/ops/commit/d64661547d9e54fe1af1f1e8fc56094510a50aaf)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about-rust**) export the resolved workspace member view - ([a1aa792](https://github.com/rsvalerio/ops/commit/a1aa792537362f8e8cfc87f4549d1635dca95c21)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) file TASK-1671..1682 to empty the clippy allow block - ([0eb6c71](https://github.com/rsvalerio/ops/commit/0eb6c712a58777c761015b69ba9899cd8c580996)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.42.0](https://github.com/rsvalerio/ops/compare/5495c49316e999739e910dd81188ab4428d6756d..v0.42.0) - 2026-08-23
#### 📚 Documentation
- update command-mappings references - ([2cfd78a](https://github.com/rsvalerio/ops/commit/2cfd78ad1b02b8a4e4c5e03d352b08a51df8c9c6)) - [@rsvalerio](https://github.com/rsvalerio)
- sync README and AGENTS.md with the current CLI surface - ([fd94b64](https://github.com/rsvalerio/ops/commit/fd94b641c45cc77f6e6aa57963fab09cffdbe407)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚀 Features
- (**qa**) fold nextest commands and qa legs into the rust stack defaults - ([5495c49](https://github.com/rsvalerio/ops/commit/5495c49316e999739e910dd81188ab4428d6756d)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- update run-before-push to use qax instead of qa - ([babc41b](https://github.com/rsvalerio/ops/commit/babc41b14f9df2d949e6154d30864af86e7ce280)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.41.0](https://github.com/rsvalerio/ops/compare/e4a3cd1b47e6efcba4003ce0e504f5b1c95ad8ee..v0.41.0) - 2026-08-23
#### 🚀 Features
- (**runner**) render builtin commands as ops subcommand - ([e4a3cd1](https://github.com/rsvalerio/ops/commit/e4a3cd1b47e6efcba4003ce0e504f5b1c95ad8ee)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- Update crates/core/src/config/commands.rs 🐰 - ([f92b6f3](https://github.com/rsvalerio/ops/commit/f92b6f3f904057353472cba09533c17141c2d9cf)) - [@rsvalerio](https://github.com/rsvalerio), coderabbitai[bot]

- - -

## [v0.40.0](https://github.com/rsvalerio/ops/compare/4d8397580e8db64922daba285883931ec6c82eac..v0.40.0) - 2026-08-23
#### 🚀 Features
- (**qa**) wire the sec scanner into the qa composite - ([4d83975](https://github.com/rsvalerio/ops/commit/4d8397580e8db64922daba285883931ec6c82eac)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**hook-common**) use is_ok_and for the skip env check - ([b3e09a2](https://github.com/rsvalerio/ops/commit/b3e09a2f4c1de9d2640883fe8711d41d99fb9be4)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.39.0](https://github.com/rsvalerio/ops/compare/43515288bf7adc89380ae8c7dc11076409703c83..v0.39.0) - 2026-08-19
#### 🚀 Features
- (**test-coverage**) hint how to install cargo-llvm-cov when coverage collect fails - ([30cdbd9](https://github.com/rsvalerio/ops/commit/30cdbd9c4da4ad41618ca9e651889b86ae75d0b5)) - Rodrigo Valerio, Claude
#### 🐛 Bug Fixes
- (**extension**) render the full error chain in DataProviderError display - ([4351528](https://github.com/rsvalerio/ops/commit/43515288bf7adc89380ae8c7dc11076409703c83)) - Rodrigo Valerio, Claude
- apply CodeRabbit auto-fixes - ([6d600c3](https://github.com/rsvalerio/ops/commit/6d600c33da03e82e450d3b98d55a8875f775082d)) - coderabbitai[bot], CodeRabbit

- - -

## [v0.38.0](https://github.com/rsvalerio/ops/compare/49f140ea25fe972dc878cecc057a55161ae733bf..v0.38.0) - 2026-08-18
#### 🚀 Features
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**tools**) remove the ops tools extension and its [tools] config section - ([49f140e](https://github.com/rsvalerio/ops/commit/49f140ea25fe972dc878cecc057a55161ae733bf)) - Rodrigo Valerio
#### 📚 Documentation
- drop ops tools references from the README - ([0cbdd69](https://github.com/rsvalerio/ops/commit/0cbdd690ee1058d9321949406ffd9e1b400e6b79)) - Rodrigo Valerio

- - -

## [v0.37.0](https://github.com/rsvalerio/ops/compare/7218bb2ec09f24e128bbbd10b57896648661598c..v0.37.0) - 2026-08-18
#### 🚀 Features
- adopt cargo-nextest as the workspace test runner - ([5ecdf13](https://github.com/rsvalerio/ops/commit/5ecdf13cdca8ac0930dda9193e8c525a366d8e53)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**clippy**) record the settled policy, MSRV rationale and exception census - ([92fbe0f](https://github.com/rsvalerio/ops/commit/92fbe0f0d63d1bbf1b2b873bb805db175490bb47)) - Rodrigo Valerio
- (**clippy**) document lint policy, exceptions and how to add one - ([e6de2ac](https://github.com/rsvalerio/ops/commit/e6de2ac199ca5fd9a579d22766b8a520675a1828)) - Rodrigo Valerio
- (**duckdb**) record the Phase 3 dry-run verification - ([afbc740](https://github.com/rsvalerio/ops/commit/afbc74015a7ebf844c88d1cf9aa9cf0a756ae5f8)) - Rodrigo Valerio, Claude
- document error conditions and add must_use attributes workspace-wide - ([932c76f](https://github.com/rsvalerio/ops/commit/932c76f227cc958e9a884c8d73be17697ad4604e)) - Rodrigo Valerio
#### 🧪 Testing
- (**about**) assert operation counts instead of wall-clock time - ([7891deb](https://github.com/rsvalerio/ops/commit/7891deb42111946f8b5e3383ca1b862cc59ad708)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**about**) serialize every test that reaches the typed manifest cache - ([29f5dab](https://github.com/rsvalerio/ops/commit/29f5dabe401df1f7300c830f7b08535481351282)) - Rodrigo Valerio
- (**core**) test the poison breadcrumb on a local mutex, not the global cache - ([7aefde0](https://github.com/rsvalerio/ops/commit/7aefde0b7820ba126c893f2512ae26f58a18fcc5)) - Rodrigo Valerio
- (**core,runner**) drop two wall-clock assertions that cannot fail except under load - ([71fb164](https://github.com/rsvalerio/ops/commit/71fb164063784cbdb972d6e3e49404ab9225cb2b)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**git**) pin a global tracing dispatcher in the config capture test - ([e1704e5](https://github.com/rsvalerio/ops/commit/e1704e542a3562a2148562679af5028e3cf0d330)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**tools**) co-locate tests with the modules they cover - ([1935793](https://github.com/rsvalerio/ops/commit/19357935f59cd282b960890908e143fe09c75fd8)) - Rodrigo Valerio
#### 🔧 Build System
- (**duckdb**) link a prebuilt libduckdb instead of compiling the amalgamation - ([a4884d6](https://github.com/rsvalerio/ops/commit/a4884d6ebe85cd46f7118f404939b49258733785)) - Rodrigo Valerio, Claude
- (**lints**) raise rust-version to 1.88 and enforce the remaining pedantic lints - ([d6df7a3](https://github.com/rsvalerio/ops/commit/d6df7a3a5bbe81189eb9a3bba39e5a93ab769274)) - Rodrigo Valerio
- (**lints**) centralize clippy and rustc policy in [workspace.lints] - ([7218bb2](https://github.com/rsvalerio/ops/commit/7218bb2ec09f24e128bbbd10b57896648661598c)) - Rodrigo Valerio
- (**msrv**) declare rust-version 1.97 and write timeouts in minutes - ([bc5217d](https://github.com/rsvalerio/ops/commit/bc5217d5d1dc345e458a7b66ab1781e129d17542)) - Rodrigo Valerio
#### 🔄 CI/CD
- (**bump**) call forge's bump workflow at @v1 again - ([e300309](https://github.com/rsvalerio/ops/commit/e300309e17a14aac9c4eb05a9f43dd4039030da3)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**msrv**) build on the declared rust-version and pin clippy.toml to it - ([a5bff04](https://github.com/rsvalerio/ops/commit/a5bff04a12f53b36f252f87577291c5bdcfbb89c)) - Rodrigo Valerio
- (**release**) install the workspace-pinned Rust toolchain on build legs - ([4f733c2](https://github.com/rsvalerio/ops/commit/4f733c28572585f33b6af7ea8a7ccaee24ec6a86)) - Rodrigo Valerio, Claude
#### 🚜 Refactoring
- (**core**) split config/mod.rs into root, sections, command_id and init - ([d0c79f1](https://github.com/rsvalerio/ops/commit/d0c79f1b5da68a705f847aab636e17aa88c0c848)) - Rodrigo Valerio
- (**deps**) co-locate tests with the modules they cover - ([cf1ce96](https://github.com/rsvalerio/ops/commit/cf1ce9674d155a0b843f2453c8b76d6873c2b931)) - Rodrigo Valerio
- (**metadata**) build cargo-metadata test fixtures from a shared module - ([aa95980](https://github.com/rsvalerio/ops/commit/aa9598021f79af4f4fec6d2481642b0ccef1a8ac)) - Rodrigo Valerio
- take parameters by reference or Copy where they are not consumed - ([27356eb](https://github.com/rsvalerio/ops/commit/27356eb2b2450ad9ca4fedb6cbb37d4cc7eadf0b)) - Rodrigo Valerio
- satisfy clippy::pedantic across the workspace - ([cfb03a9](https://github.com/rsvalerio/ops/commit/cfb03a9343ab3336f228c648c839d89ee01d0892)) - Rodrigo Valerio
#### ⚙️ Miscellaneous
- (**backlog**) close TASK-1664 with the AC #6 closeout - ([2b20718](https://github.com/rsvalerio/ops/commit/2b207188795810277270a754cd8d517d3b5bce32)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**backlog**) record AC #6 progress on TASK-1664 - ([570970f](https://github.com/rsvalerio/ops/commit/570970fa007796989c47f4c58933af17b2d82f67)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**backlog**) close TASK-1540 and code-review waves 122 and 124 - ([50333e4](https://github.com/rsvalerio/ops/commit/50333e42d54e0036aaf0fe121493e1a061a53f06)) - Rodrigo Valerio
- (**backlog**) close TASK-1670 with the deps split write-up - ([b1281a7](https://github.com/rsvalerio/ops/commit/b1281a79d0868250f31c228e6328b4c7d33f44f1)) - Rodrigo Valerio
- (**backlog**) record the typed-manifest-cache race on TASK-1664 - ([5d59cf7](https://github.com/rsvalerio/ops/commit/5d59cf786bc5b8a726b83e23c1eb83ab6c87f730)) - Rodrigo Valerio
- (**backlog**) record the poison-breadcrumb fix on TASK-1664 - ([8d3e3c0](https://github.com/rsvalerio/ops/commit/8d3e3c01e77d638aa3e63b377b30bd4b14fd2852)) - Rodrigo Valerio
- (**backlog**) record the MSRV CI guard on TASK-1669 - ([58a7819](https://github.com/rsvalerio/ops/commit/58a7819d492d1d7ebe03d8c552d6d7b5e22530f1)) - Rodrigo Valerio
- (**backlog**) record the 1.97 floor decision on TASK-1669 - ([457c6a5](https://github.com/rsvalerio/ops/commit/457c6a5649efdd9aa7721e8b8d5312971fe3cd9c)) - Rodrigo Valerio
- (**backlog**) close TASK-1666, TASK-1668, TASK-1669; file TASK-1670 - ([7b47f36](https://github.com/rsvalerio/ops/commit/7b47f36ee5e9a6971d60f1ce14978f6b85e5241b)) - Rodrigo Valerio
- (**backlog**) close TASK-0137, TASK-0165, TASK-1567; file TASK-1666, TASK-1667 - ([a5f3039](https://github.com/rsvalerio/ops/commit/a5f3039e7f016c94b88c32c5c41b57294e8672e7)) - Rodrigo Valerio
- Merge pull request #21 from rsvalerio/refactor/enforce-pedantic-and-raise-msrv - ([dc29fe5](https://github.com/rsvalerio/ops/commit/dc29fe54f4ee13c985bdbc9d6e0f1f485c22fb9b)) - [@rsvalerio](https://github.com/rsvalerio)
- Merge pull request #22 from rsvalerio/fix/ops-root-cache-serial-group - ([47b75e3](https://github.com/rsvalerio/ops/commit/47b75e36ef32eb57df659bcce8fbcbde2b28f176)) - [@rsvalerio](https://github.com/rsvalerio)
- Merge pull request #20 from rsvalerio/refactor/lint-policy-and-module-splits - ([ab6f2e5](https://github.com/rsvalerio/ops/commit/ab6f2e53949bc5c85ad512e37ed652034620044c)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.36.2](https://github.com/rsvalerio/ops/compare/60a78e001f3a2e9de8d8edb2b1573d96301ecf16..v0.36.2) - 2026-08-15
#### 🐛 Bug Fixes
- (**tools**) cargo --list probe misreads every tool as missing under forced colour - ([f54757e](https://github.com/rsvalerio/ops/commit/f54757e348ff2e464dc620f69702e4e6fbb04f91)) - Rodrigo Valerio
#### 📚 Documentation
- (**changelog**) flag the v0.36.1 breaking change and how to fix it (#17) - ([ed8adf9](https://github.com/rsvalerio/ops/commit/ed8adf993d44e51f474b94ab9e1683de9b6d603a)) - [@rsvalerio](https://github.com/rsvalerio)
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) (**releasing**) document that squash merges drop commit subjects - ([e50c832](https://github.com/rsvalerio/ops/commit/e50c832290f2ac03c978019eed6ddccec47d46fe)) - Rodrigo Valerio
#### 🧪 Testing
- (**core,runner**) replace wall-clock assertions with behavioural seams - ([98e9ef6](https://github.com/rsvalerio/ops/commit/98e9ef62fda7bce795da24c8b0c8076dcf84096d)) - Rodrigo Valerio
- (**runner**) assert step duration at nanosecond, not millisecond, granularity - ([6e795fc](https://github.com/rsvalerio/ops/commit/6e795fc5b86ea01326d3c53a9ce42a8f92a905c8)) - Rodrigo Valerio
- (**tools**) make the fake-cargo fixture argument-position independent - ([d9bd7ab](https://github.com/rsvalerio/ops/commit/d9bd7ab54cd1b5340ba7319985d5fa18723a1250)) - Rodrigo Valerio
#### 🔄 CI/CD
- run the full test suite, not only ignored tests - ([7257e53](https://github.com/rsvalerio/ops/commit/7257e5360a2aaf2bdba5e234781aab02a5248803)) - Rodrigo Valerio
#### ⚙️ Miscellaneous
- (**backlog**) triage nine stale In Progress tasks - ([f3cc88e](https://github.com/rsvalerio/ops/commit/f3cc88e4acc9abea8725aea19ceb8f178cddb923)) - Rodrigo Valerio
- (**backlog**) close TASK-1656..1663 as done - ([60a78e0](https://github.com/rsvalerio/ops/commit/60a78e001f3a2e9de8d8edb2b1573d96301ecf16)) - Rodrigo Valerio
- Merge pull request #19 from rsvalerio/fix/ci-runs-full-test-suite - ([0061411](https://github.com/rsvalerio/ops/commit/0061411cf249f4d35c23d3b7f7e94daca921d142)) - [@rsvalerio](https://github.com/rsvalerio)
- Merge pull request #18 from rsvalerio/docs/breaking-changes-squash-caveat - ([50a1058](https://github.com/rsvalerio/ops/commit/50a10585995a07eecdc43b2915a7e2ca1344c7d9)) - [@rsvalerio](https://github.com/rsvalerio)
- Merge pull request #16 from rsvalerio/chore/backlog-triage-stale-in-progress - ([591630c](https://github.com/rsvalerio/ops/commit/591630c38934214ebecc0b580b77cd86c330de83)) - [@rsvalerio](https://github.com/rsvalerio)
- Merge pull request #15 from rsvalerio/chore/backlog-reconcile-1656-1663 - ([c73bb89](https://github.com/rsvalerio/ops/commit/c73bb897bba922258170baa171cada0e063e79df)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.36.1](https://github.com/rsvalerio/ops/compare/8468d674d01c9aa92cbd3d1ee01312a1f425651c..v0.36.1) - 2026-08-15

> **⚠️ Breaking change, despite the patch version number.**
>
> This release contains a breaking change but is versioned as a patch
> (`0.36.0` → `0.36.1`). That is expected, not an oversight: while the project
> is on `0.y.z`, `cog bump --auto` [will not move it to `1.0.0`](https://docs.cocogitto.io/guide/bump.html)
> for a breaking change, so the version falls through to the `fix:` rule. See
> "Breaking Changes" in `docs/releasing.md`.
>
> The consequence is that the version number alone does not warn you, hence
> this note.
>
> **What changed.** A `.ops.toml` command group (`commands = [...]`) tree is
> expanded into one flat plan and scheduled as a single unit, so the `parallel`
> and `fail_fast` flags are plan-wide. Previously they were OR-folded across the
> tree, which let one `parallel = true` group silently promote an entire
> `parallel = false` plan to parallel — the config said sequential and the steps
> ran concurrently. Such a config is now **rejected** instead of running.
>
> **Who is affected.** Only configs that nest groups with *differing* `parallel`
> or `fail_fast` values. Flat configs, and nested groups whose flags agree, are
> unaffected. No stack default triggers it.
>
> **What you will see.**
>
> ```console
> $ ops verify
> ops: error: conflicting `parallel` in the plan for `verify`: `verify` sets parallel = false, but `lint` sets parallel = true
> ops: error:   composite commands are flattened into one plan and scheduled as a single unit, so mixed `parallel` values cannot both be honoured
> ops: error:   fix: make them agree — set `lint.parallel = false`, or set `verify.parallel = true`
> ```
>
> **How to fix.** Make the flags agree, as the error says. Choose `false`
> throughout if any step in the plan writes files another step reads;
> choose `true` throughout if the whole plan is safe to run concurrently.
>
> Expressing "run these groups in order, but let the steps inside one group run
> together" is not supported today — see the "Command groups and scheduling"
> section of the README.

#### 🐛 Bug Fixes
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) composite scheduling correctness and CI supply-chain hardening (#14) - ([81e514d](https://github.com/rsvalerio/ops/commit/81e514d2c5b0d2baac1564c92259aae5887e705f)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**bump**) pin forge to v0.2.0 rather than the v1 tag - ([617192d](https://github.com/rsvalerio/ops/commit/617192d7dd4b7ae9162d96f83c9a122f442c4a5a)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**release**) Merge pull request #13 from rsvalerio/ci/dispatch-releases - ([1f28b44](https://github.com/rsvalerio/ops/commit/1f28b449f18f94232ab5659febcd838696a3840d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**release**) trigger releases by dispatch instead of tag push - ([8468d67](https://github.com/rsvalerio/ops/commit/8468d674d01c9aa92cbd3d1ee01312a1f425651c)) - Rodrigo Valerio, Claude Opus 5 (1M context)

- - -

## [v0.36.0](https://github.com/rsvalerio/ops/compare/574926793f7249c0cfb18a9a83669ead9bf5be21..v0.36.0) - 2026-08-13
#### 🚀 Features
- (**about**) add `ops about loc` splitting production, test and example lines - ([14aa874](https://github.com/rsvalerio/ops/commit/14aa874576966246844fb57d3cfd9fdaa4b3c964)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**duckdb**) add Rust LOC region queries over rust_loc_summary - ([6814ad7](https://github.com/rsvalerio/ops/commit/6814ad78a7b5822f03b7c2889b3d3f0554881711)) - Rodrigo Valerio, Claude Opus 5 (1M context)
#### 🐛 Bug Fixes
- (**core**) bound the pipe drain after a subprocess timeout - ([a5fc809](https://github.com/rsvalerio/ops/commit/a5fc8091c566e4283afc9077324dfa365365cac7)) - Rodrigo Valerio, Claude Opus 5 (1M context)
#### 📚 Documentation
- (**readme**) document `ops about loc` and how it differs from `about code` - ([ff88dcf](https://github.com/rsvalerio/ops/commit/ff88dcf992830538ec53a7d6a533ca640a13ba81)) - Rodrigo Valerio, Claude Opus 5 (1M context)
#### 🧪 Testing
- (**run-before-commit**) retry fake-git exec on ETXTBSY - ([8cee2ac](https://github.com/rsvalerio/ops/commit/8cee2ac99467225c9e76b51f37a03d9fffaa48a0)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**tracing**) pin a global dispatcher so parallel log captures survive - ([55202b4](https://github.com/rsvalerio/ops/commit/55202b42c66f719a58cc179f028c093a31d312c3)) - Rodrigo Valerio, Claude Opus 5 (1M context)
#### 🔄 CI/CD
- (**bump**) call forge's shared bump workflow - ([0626a6e](https://github.com/rsvalerio/ops/commit/0626a6e8da164155401c06c64bc460675acad2b1)) - Rodrigo Valerio, Claude Opus 5 (1M context)
- (**bump**) publish the bump commit and tag as Verified (#9) - ([5749267](https://github.com/rsvalerio/ops/commit/574926793f7249c0cfb18a9a83669ead9bf5be21)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 5 (1M context), Claude Opus 5 (1M context), Claude Opus 5 (1M context), Claude Opus 5 (1M context)
#### ⚙️ Miscellaneous
- Merge pull request #11 from rsvalerio/fix/test-stability - ([08c443c](https://github.com/rsvalerio/ops/commit/08c443cc29bf89599de468ce4e0e2d3215ed0c2a)) - [@rsvalerio](https://github.com/rsvalerio)
- Merge pull request #10 - ([afd3fd7](https://github.com/rsvalerio/ops/commit/afd3fd7cbcfd0d54255da26dbd4e9f73d70abefe)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.35.0](https://github.com/rsvalerio/ops/compare/38404f9b5f82b3312b9e30e0cbaa7e10375d1545..v0.35.0) - 2026-08-09
#### 🚀 Features
- (**rust-loc**) split Rust LOC into production, test and example (#8) - ([8b9a55f](https://github.com/rsvalerio/ops/commit/8b9a55f07679135f1b819eff151fa98ac369c0f9)) - [@rsvalerio](https://github.com/rsvalerio), Claude
#### 🔄 CI/CD
- use client-id for GitHub App token minting (#7) - ([110498e](https://github.com/rsvalerio/ops/commit/110498ebdc5d7a406aac808052e519efefc1cdae)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) track bump.yml missing --skip-ci flag - ([9932333](https://github.com/rsvalerio/ops/commit/993233380b3fc707c86f8a4b06ae97aa2fd8112b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**changelog**) dedupe the duplicated v0.34.1 section - ([38404f9](https://github.com/rsvalerio/ops/commit/38404f9b5f82b3312b9e30e0cbaa7e10375d1545)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.34.1](https://github.com/rsvalerio/ops/compare/84742919f413cde73af7ae1762d99bac950bba05..v0.34.1) - 2026-08-08
#### 🐛 Bug Fixes
- (**rust**) check, lint and build every target by default - ([46ad4e0](https://github.com/rsvalerio/ops/commit/46ad4e03eb474d28d0ef4211e67ef34379068d94)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- spec Verified bump commits via Git Data API - ([8474291](https://github.com/rsvalerio/ops/commit/84742919f413cde73af7ae1762d99bac950bba05)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.8 (1M context)
#### 🔧 Build System
- (**deps**) add ignore crate for gitignore support - ([ff55835](https://github.com/rsvalerio/ops/commit/ff558358ad287ea249eeae26c94d2d6865070b0b)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**discovery**) use ignore crate to honor gitignore patterns - ([23aa465](https://github.com/rsvalerio/ops/commit/23aa465103c659402f66010e4d9da9a6ce74bac7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**gradle-lexer**) simplify extract_quoted with early return - ([aeb6561](https://github.com/rsvalerio/ops/commit/aeb656128b9270f3d3a16144f040ff557847e1b3)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) track findings surfaced by the Rust defaults fix - ([f06740d](https://github.com/rsvalerio/ops/commit/f06740ddb8079a2c76ab785d9b522d69c10846a7)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.34.0](https://github.com/rsvalerio/ops/compare/e3ce909df497f0fbf81d80ab5078933beb6ce649..v0.34.0) - 2026-06-28
#### 🚀 Features
- (**cli**) add security command - ([e3ce909](https://github.com/rsvalerio/ops/commit/e3ce909df497f0fbf81d80ab5078933beb6ce649)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add report module and rendering - ([a070eb6](https://github.com/rsvalerio/ops/commit/a070eb6b95bf10cbd5b0f00c119c256f338429f6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- update command mappings for new security command - ([e003342](https://github.com/rsvalerio/ops/commit/e0033422b0cc047ed2d05d2c67721802595980ed)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- update lock file - ([ea32b9d](https://github.com/rsvalerio/ops/commit/ea32b9d306ab220c705ff155ea2e7e126e95aa27)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**deps**) reorganize and improve formatting logic - ([16060ef](https://github.com/rsvalerio/ops/commit/16060ef2a0ec887f5f4d60cc0f469f36adf03025)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) extract theme types and refactor configurable system - ([a699993](https://github.com/rsvalerio/ops/commit/a6999931a9c05eabf6ab16ae4576480ec737b686)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**config**) add security command to default stack configurations - ([c877623](https://github.com/rsvalerio/ops/commit/c877623da72d2a43777b3dd18201a71080e8b671)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.33.0](https://github.com/rsvalerio/ops/compare/5e43b356517b41c93367a613dce378498a7eff8c..v0.33.0) - 2026-06-14
#### 🚀 Features
- (**stack**) add Vite detection and configuration - ([5e43b35](https://github.com/rsvalerio/ops/commit/5e43b356517b41c93367a613dce378498a7eff8c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**test-coverage**) write llvm-cov JSON to file to prevent stdout truncation - ([4779961](https://github.com/rsvalerio/ops/commit/477996167861e75c2dd3e04ab01c2755ab6e9d16)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**stacks**) add Vite to command mappings and stack reference - ([2c7e708](https://github.com/rsvalerio/ops/commit/2c7e708ae97a25b85dcedb60c2f224799ac4add0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- (**workflows**) remove redundant comments and obsolete install job - ([c6dbc07](https://github.com/rsvalerio/ops/commit/c6dbc07ab8c2e8067bda15d32415591a1580c840)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.32.0](https://github.com/rsvalerio/ops/compare/e8aa16cdbea7586f82acdefbcd19fac4a72ace95..v0.32.0) - 2026-06-07
#### 🚀 Features
- (**cli**) add import-makefile command to import Makefile targets as ops commands - ([4e267ab](https://github.com/rsvalerio/ops/commit/4e267ab69a03177cba6b626e9b6bd3a12ca4f33f)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**ci**) refine HOMEBREW_TAP_TOKEN check to match actual secret usage in release.yml - ([e5c16e0](https://github.com/rsvalerio/ops/commit/e5c16e0e195f952171c20ed33c64f4986b8955b4)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**runner,terraform**) fix compute_channel_capacity doc, improve error context in terraform plan - ([47f272b](https://github.com/rsvalerio/ops/commit/47f272b594189edf0a06605c679545feb76626fd)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cargo-toml**) wave-136 rename overstated test name, split 110-line symlink test, replace Display substring assertions with variant match (TEST-2 TEST-11 FN-1 TASK-1502 TASK-1503 TASK-1504) - ([f2d7fcf](https://github.com/rsvalerio/ops/commit/f2d7fcfd1f08bbbc728d2e487db9bce4334d7588)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### 🔧 Build System
- inherit workspace lints across crates and extensions - ([7e1d27b](https://github.com/rsvalerio/ops/commit/7e1d27b109a16a9b4210945cc7fa34cc03107274)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- upgrade GitHub Actions checkout from v4 to v6 - ([55aebd0](https://github.com/rsvalerio/ops/commit/55aebd0d1ed252bffb8ee4982fd52a5206ac26d4)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cargo-toml**) wave-135 extract workspace_root module, dedup walk scaffolding, replace full TOML parse with line scan, document silently dropped dep overrides (ARCH-1 DUP-1 PERF-3 READ-4 TASK-1497 TASK-1498 TASK-1505 TASK-1512) - ([3260d48](https://github.com/rsvalerio/ops/commit/3260d4806826f056e6dca79f997b250dc35436cf)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cargo-toml**) wave-134 wrap parse return type in crate-local ParseError, add section field to MissingWorkspaceDependency, attach context to resolve_root propagation (ERR-2 ERR-4 TASK-1508 TASK-1509 TASK-1510) - ([26f78d1](https://github.com/rsvalerio/ops/commit/26f78d168810906be76a1a43eaeb24687f0d179b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cargo-toml**) wave-133 add #[must_use] to constructors, derive Debug on Extension/Provider, remove stale #[allow(unused_imports)] and blanket #[allow(dead_code)], clarify PublishSpec::is_publishable None semantics, drop redundant linkme dev-dep, simplify resolve_root Ok(x?) to map_err (API-5 READ-5 API-3 API-1 VER-1 TRAIT-1 PATTERN-1 TASK-1499 TASK-1500 TASK-1501 TASK-1506 TASK-1507 TASK-1511 TASK-1513) - ([e8aa16c](https://github.com/rsvalerio/ops/commit/e8aa16cdbea7586f82acdefbcd19fac4a72ace95)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**config**) extract insert_command helper and expose new config API - ([91c4867](https://github.com/rsvalerio/ops/commit/91c4867a1b4228e57d0f0fabd8fd0fa832bbad50)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) wave-140 add #[must_use] to pub parsers/formatters, replace type aliases with newtypes, preserve error source chain via .context(), replace classify_code linear scan with match, normalise stderr trim before truncate (API-5 PATTERN-1 ERR-4 PATTERN-3 SEC-21 TASK-1514 TASK-1519 TASK-1523 TASK-1528 TASK-1531 TASK-1533) - ([63578ce](https://github.com/rsvalerio/ops/commit/63578ced18b6b01eb9de97c4491250b696e4f841)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) wave-139 add context to build_user_context current_dir, extract tracing-capture test helper, use Arc::unwrap_or_clone in run_deps, type DenyLine.fields directly as DiagnosticFields, take ownership in resolve_package (ERR-4 DUP-3 PERF-3 TASK-1493 TASK-1494 TASK-1496 TASK-1524 TASK-1529) - ([7d8cf3d](https://github.com/rsvalerio/ops/commit/7d8cf3d5d71ad29022c90d5d73f94b45811ac717)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) wave-138 return Cow from SeverityClass::style, inline severity_icon/colorize_severity wrappers, consolidate format_bans_summary with class-driven loop, unify format_severity_section row-emit path, table-drive has_issues DenyEntry sections (PERF-3 FN-1 DUP-3 READ-5 TASK-1495 TASK-1517 TASK-1520 TASK-1521 TASK-1525 TASK-1526 TASK-1530) - ([bdd08ae](https://github.com/rsvalerio/ops/commit/bdd08ae7b139664b87a3c1e6037146e23b5569b3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) wave-137 fix body_lines pre-separator inflation, extract classify/drift/slice helpers, replace bool with UpgradeKind enum, deduplicate row-write, rewrite separator_columns with iterator (PATTERN-1 FN-4 FN-1 DUP-1 TASK-1492 TASK-1515 TASK-1516 TASK-1518 TASK-1522 TASK-1527 TASK-1532) - ([4684ea3](https://github.com/rsvalerio/ops/commit/4684ea38596c37237526b7f9fe31e2823f992398)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) add task definitions from code review - ([88915dc](https://github.com/rsvalerio/ops/commit/88915dcb0f375ac2506d981a4c11ee25e541832b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-140 — deps error handling, security, API & type quality - ([c94c619](https://github.com/rsvalerio/ops/commit/c94c619b1f20337952c4752e8ce776114691b08c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-139 — deps performance, allocation & test scaffolding - ([dca55cd](https://github.com/rsvalerio/ops/commit/dca55cd226a84db558fa5370f526c929c99d34c5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-138 — deps formatting, severity & output helpers - ([5979a44](https://github.com/rsvalerio/ops/commit/5979a44efb4b004e604e4eaa866c96361110cb59)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-137 — deps upgrade-table parsing & format - ([28bd0ed](https://github.com/rsvalerio/ops/commit/28bd0ed3fdbdc94d180bc2bd1c911f7158979dfb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave-136 — cargo-toml test quality - ([5ae5f69](https://github.com/rsvalerio/ops/commit/5ae5f690a2307d6d4ed21ce77a5e9897cf1e0c01)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave-135 — cargo-toml architecture, dedup & perf - ([11161b3](https://github.com/rsvalerio/ops/commit/11161b3f16abebe4709283b79d254fcdd59ff500)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave-134 — cargo-toml error handling hygiene - ([d25e0c5](https://github.com/rsvalerio/ops/commit/d25e0c5ec0e578ffec7980d12c7861eb1c624106)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave-133 — cargo-toml API, lint & readability hygiene - ([2bcebac](https://github.com/rsvalerio/ops/commit/2bcebac47d7281558bbee2b153cba1e39decc62b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)

- - -

## [v0.31.0](https://github.com/rsvalerio/ops/compare/304ce5edfea0fe275f3c82dc396af7e5bc4c81aa..v0.31.0) - 2026-05-22
#### 🚀 Features
- (**cli**) add check-json and check-yaml config checker subcommands - ([304ce5e](https://github.com/rsvalerio/ops/commit/304ce5edfea0fe275f3c82dc396af7e5bc4c81aa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) register config checkers as builtin commands - ([e0fce55](https://github.com/rsvalerio/ops/commit/e0fce55633c1e166ec3c76323467fca2c244b8ba)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**config-checkers**) harden error handling, add size cap, JSON5 rename - ([fdd5b57](https://github.com/rsvalerio/ops/commit/fdd5b578b18f3702dab2feea9d16f424ba86f3ce)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### 📚 Documentation
- remove obsolete terraform plan summary - ([018cd69](https://github.com/rsvalerio/ops/commit/018cd6960a3632192feba516e0b518f91ece41a8)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**deps**) update arrow to 58.3.0 and hashbrown to 0.17.1 - ([11abfa1](https://github.com/rsvalerio/ops/commit/11abfa159c9255d7c6adeef37dd3b140360a1677)) - [@rsvalerio](https://github.com/rsvalerio)
- add ops-config-checkers extension crate - ([0d519d0](https://github.com/rsvalerio/ops/commit/0d519d0372ab2ee3384703f9df223884572d1d00)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) simplify extension loader test for generic extensions - ([7ca845f](https://github.com/rsvalerio/ops/commit/7ca845fa266691566404e8cefed9f79d71dcf4a5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust**) wave-130 promote install_*_with_timeout to pub, log kill/wait failures on timeout path, rename install-side timeout module, add #[must_use] to pure tools queries, gate install-timeout tests to cfg(unix), drop dead ProbeOutcome::map, add validate_rustup_toolchain accepting '.' for version-pinned identifiers, mark ProbeOutcome #[non_exhaustive], split get_active_toolchain into Resolved/None/ProbeFailed via ActiveToolchain (API-3 ERR-9 READ-1 API-5 TEST-19 READ-7 ERR-2 API-1 ERR-1 TASK-1581 TASK-1584 TASK-1585 TASK-1586 TASK-1591 TASK-1592 TASK-1608 TASK-1615 TASK-1619) - ([d8994aa](https://github.com/rsvalerio/ops/commit/d8994aa982c38c3225702b5e7cae8c93a7498b56)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust**) wave-129 hoist PATHEXT out of find_on_path_in loop, pair cargo built-in / rustup target arch lists with drift-detection tests, strip rule IDs from probe timeout warn, surface per-entry read_dir errors in capture_path_index_from, precompute cargo-list / rustup-components hash sets in collect_tools, extend PathIndex case-folding to macOS (PERF-3 PATTERN-1 READ-2 ERR-7 CONC-7 TASK-1580 TASK-1582 TASK-1583 TASK-1605 TASK-1614 TASK-1616 TASK-1617) - ([04cf7f4](https://github.com/rsvalerio/ops/commit/04cf7f4836d77a89857c252c229489800a4409df)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops-duckdb**) wave-132 wrap extra_opts in ExtraOpts newtype with validating constructor, rename query::helpers::TableName to QueryTableName, make SourceName/WorkspaceRoot fields private with ::new/::as_*, add #[must_use] to get_source_checksum / escape_sql_string / sanitize_path_for_sql, collapse create_table_from_json_sql to a single format!, add phase+table_name with_context to provide_via_ingestor, generalise query_project_row helper and route query_project_coverage / query_project_scalar through it, pin select_expr to &'static str, extract rename_json_to_done / unlink_and_remove_sidecar from cleanup_artifacts, switch downcast_duckdb to Option<&Arc<...>> (SEC-12 READ-1 API-2 API-5 READ-8 ERR-4 DUP-1 FN-1 OWN-6 TASK-1623 TASK-1624 TASK-1625 TASK-1626 TASK-1627 TASK-1628 TASK-1629 TASK-1630 TASK-1631 TASK-1632 TASK-1633) - ([fc1df28](https://github.com/rsvalerio/ops/commit/fc1df287fee302721102867ec77b48439e3423b8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**ops-git**) wave-131 move SEC-33 cap check above lossy UTF-8 decode so in-cap configs with non-UTF-8 bytes are not false-rejected, annotate parse_remote_url / read_origin_url / read_origin_url_from / read_head_branch with #[must_use], extract shared decode_quoted_body helper for git-config quoted-string escapes (ERR-1 API-5 DUP-1 TASK-1620 TASK-1621 TASK-1622 TASK-1639) - ([6d02c23](https://github.com/rsvalerio/ops/commit/6d02c23818702666042d15fb0c98a74439352d00)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) address code review findings — demote internal exports, harden error handling, add schema drift tracking (API-9 READ-1 READ-5 ERR-1 PATTERN-1 PATTERN-3 TEST-19 ARCH-11 TASK-1601 TASK-1602 TASK-1606 TASK-1609 TASK-1610 TASK-1611 TASK-1612 TASK-1613 TASK-1618) - ([2a12828](https://github.com/rsvalerio/ops/commit/2a12828758a454b7463eefefddcd385e3411fb46)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add wave-133 task definitions from test-coverage code review - ([b1edfa4](https://github.com/rsvalerio/ops/commit/b1edfa43879c47bc75a8659cdec7f48a56e27b0c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 132 — ops-duckdb SQL & schema hardening - ([66e15f6](https://github.com/rsvalerio/ops/commit/66e15f6680768595422ce3bb3200e35d81a050fb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave 128 — config-checkers hardening - ([3eb93e6](https://github.com/rsvalerio/ops/commit/3eb93e657e079183ecc033581f48274846aa8056)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)

- - -

## [v0.30.0](https://github.com/rsvalerio/ops/compare/21c3c7853f15ab302c2577844237e79c7def7ce9..v0.30.0) - 2026-05-21
#### 🚀 Features
- (**cli**) display command aliases in help output - ([e432c9f](https://github.com/rsvalerio/ops/commit/e432c9f4c9abe7d433081ffccf46c72ff11072a2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) add text-fixers subcommand and integration - ([5e8ee4d](https://github.com/rsvalerio/ops/commit/5e8ee4ddc00813d441e74ad5c4d238a340b377e5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) add text-fixers extension with discovery and fixers - ([a618b93](https://github.com/rsvalerio/ops/commit/a618b933c0922dc9f0a920b8af89b0805cf55c5d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) support builtin commands (end-of-file-fixer, trailing-whitespace) - ([6aa6842](https://github.com/rsvalerio/ops/commit/6aa6842441c4fb1651c03c7bf15761cc88ef4250)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**cli**) wave-116 OnceLock cache builtin_subcommand_names, HashSet dedupe in gather_available_commands, share Cli::command across run/dispatch, build clap tree once in hide_irrelevant_commands test (PERF-1 TEST-25 TASK-1318 TASK-1330 TASK-1368 TASK-1374) - ([214821e](https://github.com/rsvalerio/ops/commit/214821e8ef90118dfd87cffffa3ebe783016b129)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cli**) wave-117 pin error provenance in run_cmd unknown/cycle tests, gate builtin_extensions loads_all by stack-feature cfg, source stack-specific subcommand visibility from stack_specific_commands(), replace register_extension_commands_empty_inputs tautology with preservation property (TEST-11 TASK-1336 TASK-1337 TASK-1338 TASK-1362 TASK-1365) - ([41e4ca6](https://github.com/rsvalerio/ops/commit/41e4ca6473b9c28347107ea049cbaf1ff0206e59)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) assert parse-error and resolved-command output in integration tests - ([afea855](https://github.com/rsvalerio/ops/commit/afea855b80e7ed21cde7cbf24c4c9f1d82ae49f7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) consolidate duplicate BufWriter+MakeWriter scaffolds via capture_tracing - ([0361a2c](https://github.com/rsvalerio/ops/commit/0361a2c15f04547a433c8901d4a2ef72bc2058d5)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- update dependencies for text-fixers extension - ([b14bbe4](https://github.com/rsvalerio/ops/commit/b14bbe4fda9f661a7f7a4410d1d0ce39ed3ed062)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) TASK-1341 unify run_commands tap on Option<&Path> - ([93b42a2](https://github.com/rsvalerio/ops/commit/93b42a2a9159234911f0b815460d29a69a655303)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) replace Option<Option<&str>> heading sentinel with named enum - ([d8a7408](https://github.com/rsvalerio/ops/commit/d8a7408704e7c281985fcc44e93565aa7e22bc2f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) strip rule-id and task-id prefixes from source comments - ([706734e](https://github.com/rsvalerio/ops/commit/706734efa1126d35b3e3e23577f2bea285773f59)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) wave-97 config/env/logging/init hardening (API-1 ERR-9 FN-1 READ-5 READ-7 TEST-25 TASK-1312 TASK-1320 TASK-1326 TASK-1333 TASK-1369 TASK-1379) - ([58fb9a3](https://github.com/rsvalerio/ops/commit/58fb9a3545dec81108eab2fc494b622ea5639f71)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) wave-95 about/theme/tools rendering, _to seams, raw+verbose warning (API-1 ERR-1 PATTERN-1 PERF-3 READ-2 READ-5 DUP-3 TEST-11 TEST-25 TASK-1321 TASK-1332 TASK-1335 TASK-1343 TASK-1344 TASK-1345 TASK-1346 TASK-1363 TASK-1364 TASK-1367 TASK-1373 TASK-1376 TASK-1381) - ([467ba57](https://github.com/rsvalerio/ops/commit/467ba57b0a594c4262c7ddf21294c2193df21a21)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) wave-94 extension registry decomposition + show-path single-walk (API-1 ERR-1 ERR-7 FN-1 PERF-1 PERF-3 PATTERN-1 READ-5 READ-7 DUP-3 TEST-11 TEST-25 TASK-1309 TASK-1314 TASK-1315 TASK-1327 TASK-1328 TASK-1329 TASK-1340 TASK-1348 TASK-1349 TASK-1350 TASK-1351 TASK-1353 TASK-1359 TASK-1360 TASK-1366 TASK-1371 TASK-1378 TASK-1380) - ([1332ec1](https://github.com/rsvalerio/ops/commit/1332ec13a047a74a3d3267edac1dffe908a59334)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) wave-93 hook install + dispatch (API-1 PATTERN-1 READ-5 READ-7 FN-1 FN-3 ARCH ERR-9 CL-3 TASK-1307 TASK-1308 TASK-1317 TASK-1322 TASK-1323 TASK-1324 TASK-1325 TASK-1331 TASK-1347 TASK-1352 TASK-1354 TASK-1361 TASK-1375) - ([21c3c78](https://github.com/rsvalerio/ops/commit/21c3c7853f15ab302c2577844237e79c7def7ce9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli,core**) wave-118 validate_command_name returns anyhow::Result, gate Tools subcommand on stack-rust, drop dead Subcommand alias, writer seam for new-command confirmation, pin ui::error end-to-end ESC sanitisation, is_toplevel_help consumes --tap value (ERR-10 API-1 READ-5 ERR-7 PATTERN-1 TASK-1316 TASK-1319 TASK-1342 TASK-1355 TASK-1370 TASK-1377) - ([1f818c7](https://github.com/rsvalerio/ops/commit/1f818c77d48350c4762190b558364f84a6b262f4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-114 sync_parent_dir warns on open failure, ATOMIC_WRITE_FALLBACK_MODE/MASK constants, build_tmp_basename uniqueness doc (ERR-1 READ-1 READ-5 TASK-1464 TASK-1467 TASK-1476) - ([fea0175](https://github.com/rsvalerio/ops/commit/fea0175a2174425f957fbaca620153540289ba04)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-113 from_env returns Result for non-UTF-8 OPS_ROOT, canonicalize on miss only, GLOBAL_CONFIG_PATH reset-token hook (ERR-1 PERF-3 READ-1 TASK-1462 TASK-1465 TASK-1475) - ([673e81c](https://github.com/rsvalerio/ops/commit/673e81ce77b71da9900c1eed6e2b3477f0b0f7c1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-112 shared sync::lock_recover Mutex poison-recover, migrate expand & stack/detect, test-seam breadcrumb (DUP-3 ERR-1 ERR-5 TASK-1470 TASK-1474 TASK-1477) - ([eb1e5ea](https://github.com/rsvalerio/ops/commit/eb1e5ea55ab5619d214580afbdf4c8dae9e87e1a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-111 split config/loader into env/global/conf_d submodules (ARCH-1 TASK-1471) - ([ea3244c](https://github.com/rsvalerio/ops/commit/ea3244c9e9994242207d1bea7ff5b72b6089691c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-111 split subprocess into cap/drain/mod, route output_byte_cap through cached_byte_cap_env, io::copy post-cap discard & timeout-drain breadcrumb (ARCH-1 ARCH-11 ERR-1 PERF-3 TASK-1463 TASK-1466 TASK-1471 TASK-1473) - ([524af94](https://github.com/rsvalerio/ops/commit/524af94ebf1e208cdae4de1e1e66f0608b035bbb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-110 read_capped IO refuses symlinks via O_NOFOLLOW & Debug-escapes paths (SEC-25 SEC-21 TASK-1461 TASK-1468 TASK-1472) - ([8c83481](https://github.com/rsvalerio/ops/commit/8c83481456106768dc8d6fb66bda1cbe4da028a6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-109 shared capture_tracing helper, test-support Debug derives & surface-index docs (DUP-3 TRAIT-1 READ-3 TASK-1429 TASK-1433 TASK-1438) - ([ad47458](https://github.com/rsvalerio/ops/commit/ad47458a8d722d3178db978958687a7cea09120c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-108 OpsTable Debug derive, shared stdout TTY cache, terminal width memoisation, io::Error::other (TRAIT-1 PERF-3 TASK-1436 TASK-1439 TASK-1440) - ([b0be712](https://github.com/rsvalerio/ops/commit/b0be71258b0be62a4fb174e3f3c591f991fb0172)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-107 style_gated Cow, error-tail decomp/stack-ring/inline CR, format_number Cow fast path, emit_to single-write, pad bulk extend & macro doc link (PERF-1 PERF-5 READ-6 FN-1 PERF-3 TASK-1396 TASK-1397 TASK-1398 TASK-1405 TASK-1422 TASK-1428 TASK-1432 TASK-1441) - ([6209e54](https://github.com/rsvalerio/ops/commit/6209e5488400988a5c06242565ad06a963829097)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-106 subprocess drain helper, empty-EIO surfacing, shell-quote join & extension-show passthrough (DUP-4 PERF-3 ARCH-2 DUP-1 TASK-1399 TASK-1412 TASK-1426 TASK-1449) - ([cf8d2e3](https://github.com/rsvalerio/ops/commit/cf8d2e3cc9febce9d5d39a252499798d33d0d0ea)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-105 CommandSpec disambig deserialize, CommandMeta, validate cwd/control-bytes, CommandId FromStr & RunError From symmetry (API-1 ERR-1 TRAIT-1 TASK-1402 TASK-1415 TASK-1430 TASK-1431 TASK-1445 TASK-1447) - ([e5bc0fc](https://github.com/rsvalerio/ops/commit/e5bc0fc65326929526f63b4e18c1cf0a64a90289)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-104 ops_root cache LRU/canonicalise & global_config_path memo (CONC-1 PERF-3 ERR-1 READ-1 TASK-1418 TASK-1419 TASK-1423 TASK-1424 TASK-1434) - ([d9c039f](https://github.com/rsvalerio/ops/commit/d9c039fd9b617ebeee893d31420f44ac5c8ad019)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-103 env-var scan, expand-warn cap & byte-cap clamp (ERR-1 PERF-3 CONC-1 TASK-1389 TASK-1411 TASK-1414 TASK-1443 TASK-1444) - ([47456cc](https://github.com/rsvalerio/ops/commit/47456ccc1c404ee17ccf6d1f1f00a7a7e722d246)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-102 config loader/merge cwd-decoupling, loud failures & caches (PERF-3 ERR-7 ERR-4 ERR-1 READ-5 TASK-1395 TASK-1400 TASK-1401 TASK-1403 TASK-1416 TASK-1421 TASK-1446 TASK-1448) - ([01a0838](https://github.com/rsvalerio/ops/commit/01a08380fd48428dc93f86a960b2ba7bf7de4664)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-101 about-card sanitise/filter/named-spec & traits (SEC-21 PERF-3 DUP-3 READ-1 READ-2 FN-4 API-1 TRAIT-1 TASK-1390 TASK-1391 TASK-1392 TASK-1406 TASK-1407 TASK-1408 TASK-1417 TASK-1420 TASK-1427 TASK-1435 TASK-1437) - ([4c4cf8f](https://github.com/rsvalerio/ops/commit/4c4cf8ff2f31487155f7859665e040fef26c4f76)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-100 Stack enum-derived metadata, memoize default_commands & detect canonicalize (READ-6 PERF-3 ERR-1 TASK-1404 TASK-1409 TASK-1410 TASK-1413) - ([d0b0e8e](https://github.com/rsvalerio/ops/commit/d0b0e8e85d9d3609c2ab335c068d7d7260174312)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) wave-99 atomic_write & read_capped symlink/path-context/perf (SEC-25 ERR-4 FN-2 PERF-3 TASK-1388 TASK-1393 TASK-1394 TASK-1425 TASK-1442) - ([1e40640](https://github.com/rsvalerio/ops/commit/1e40640b9f3fb5515e3a896154aff9d7a30a7299)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core,cli**) wave-115 default_commands_ref borrowing accessor, preprocess_args drops args[0] clone, try_push borrows name and clones only on insert (OWN-8 TASK-1357 TASK-1358 TASK-1469) - ([d5e6919](https://github.com/rsvalerio/ops/commit/d5e69195bd125970af827ada8719c4666a1519a2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) wave-125 DataRegistry::register uses entry() parity with CommandRegistry, drive provider_name escape test through real register path, split spliced SEC-21/DUP-3 doc comments (TEST-11 READ-1 PATTERN-3 TASK-1487 TASK-1488 TASK-1489) - ([c8324f7](https://github.com/rsvalerio/ops/commit/c8324f707318320319470d7e11d0fece90817c5b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust**) wave-124 move toml to dev-deps in about, rewrite classify_member with let-else, escape PATH paths via Debug in probe/path, extract run_probe_capturing helper, extract spawn_install_with_timeout helper, replace tautological ToolStatus derive tests with Display contract pin, cache per-workspace canonical Cargo.toml map on LoadedManifest, drop owned-String dep_counts key in favour of &str borrow, rework ABA cache test to drive cached_query_project_coverage, swap typed manifest cache hit-path PathBuf clone for Arc<PathBuf> share (VER-1 PATTERN-1 ERR-7 DUP-3 TEST-1 TEST-25 PERF-3 TASK-1490 TASK-1491 TASK-1563 TASK-1564 TASK-1565 TASK-1568 TASK-1569 TASK-1570 TASK-1571 TASK-1572) - ([99255ee](https://github.com/rsvalerio/ops/commit/99255ee627c4d5cb7ecc7013af9759ef306f5d47)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**extensions-rust**) wave-121 fold parse_update_output counts into single pass, preserve RunError source chain via anyhow context, scrub control bytes in cargo stderr_tail, lift tracing-capture scaffold into helper, reject 'no active toolchain' as a toolchain name (PERF-3 ERR-4 DUP-3 SEC-21 PATTERN-1 TASK-1534 TASK-1535 TASK-1536 TASK-1537 TASK-1566) - ([73aae98](https://github.com/rsvalerio/ops/commit/73aae98ddea85d9c6d21dfdc5f9f761ee0e7f0f1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) wave-122 dedupe package_index helpers, fold cap-probe into single SQL round trip, return typed DataProviderError, derive Debug on public types, lift MetadataCaches substruct, extend JsonValueExt with array_iter/array_str_iter, split MetadataIngestor::load into named helpers, share TracingBuf in duplicate-warning tests, strengthen nonexistent-dir test, fix module preamble and ignore-doc drift, split 1288-line tests.rs into focused submodules under <400 lines each (TRAIT-1 ERR-2 FN-1 PATTERN-1 PERF-3 READ-1 READ-5 API-1 DUP-1 DUP-3 ARCH-1 TEST-1 TEST-26 TASK-1538 TASK-1539 TASK-1541 TASK-1542 TASK-1543 TASK-1544 TASK-1545 TASK-1546 TASK-1547 TASK-1548 TASK-1549 TASK-1550 TASK-1551 TASK-1552) - ([1460d83](https://github.com/rsvalerio/ops/commit/1460d83dbdc412bc81f85c6b8f0603332d2b787d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**test-coverage**) wave-123 split lib.rs into subprocess/parse/provider submodules, introduce CoverageRow as single schema source of truth, fold flatten_coverage_json into build_record+dedup_push helpers, switch dedup to HashMap::entry, factor cargo exit formatter, guard soft-fail on non-empty data array, replace include_str! grep with LLVM_COV_ARGS const slice, add must_use to public Result fns, drop duplicate linkme dev-dep, share setup_loaded_db across DuckDB integration tests (ARCH-1 ERR-1 FN-1 PATTERN-1 PATTERN-3 DUP-3 API-5 TEST-23 VER-1 TASK-1553 TASK-1554 TASK-1555 TASK-1556 TASK-1557 TASK-1558 TASK-1559 TASK-1560 TASK-1561 TASK-1562) - ([95e0b86](https://github.com/rsvalerio/ops/commit/95e0b86b402552b08f8e15507c2e56c9c5115cb4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) close task-0059 - ([72cb54a](https://github.com/rsvalerio/ops/commit/72cb54ab98363793cd77e7d432eec52d71fadc2b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) start wave-120 code review - ([82a0e97](https://github.com/rsvalerio/ops/commit/82a0e97c5ffbe9ca4615b89780c93725f648eefa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) start wave-119 code review - ([f0da859](https://github.com/rsvalerio/ops/commit/f0da8599b1207be8018561eca81410fc68e3c9fe)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-124 tasks Done; defer ARCH-1 tests.rs split - ([9227baa](https://github.com/rsvalerio/ops/commit/9227baa36db7091d4e4fedf594c26bc10dabe67a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave-123 tasks Done - ([6848ccd](https://github.com/rsvalerio/ops/commit/6848ccd20ed555afa00aaec63fbeaf2f93b8b6aa)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave-122 tasks Done; defer DUP-4 fixture dedup - ([9ea5beb](https://github.com/rsvalerio/ops/commit/9ea5beb76c7cbdfc3c9ddc1900c7e68c0d55dfe8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**backlog**) close wave-121 tasks Done - ([9e164b9](https://github.com/rsvalerio/ops/commit/9e164b9aa6b5c9180c1165d7da2e103040723e66)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-125 tasks Done - ([1d52bfd](https://github.com/rsvalerio/ops/commit/1d52bfdefe821a9baf644a4affc543d436e29150)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-118 tasks Done - ([a2abd44](https://github.com/rsvalerio/ops/commit/a2abd443f66130e046424a87997177548aac109d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-117 tasks Done - ([8fbfce6](https://github.com/rsvalerio/ops/commit/8fbfce6df609a806507ebd878aed9b5dae4a17bd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-116 tasks Done - ([0612857](https://github.com/rsvalerio/ops/commit/061285778ed5c26d47ec8f8ce79cbea8026647e5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-115 tasks Done; register wave-116/117/118 - ([d43d36b](https://github.com/rsvalerio/ops/commit/d43d36b19d6e3c43cbc667e4aef6af139f6dcf28)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-114 tasks Done - ([5d955a6](https://github.com/rsvalerio/ops/commit/5d955a613888b17b3bf13b9c8f60fd1030167426)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-113 tasks Done - ([16fb75a](https://github.com/rsvalerio/ops/commit/16fb75abae386caa5d6105e30b0b105a8a34cb67)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-112 tasks Done - ([6360e56](https://github.com/rsvalerio/ops/commit/6360e56e57e1f22e796773560290902c5147c764)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-111 tasks Done - ([60f8a83](https://github.com/rsvalerio/ops/commit/60f8a830004b6b1b961a099b0019d189463a6bd8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-110 + wave-96 tasks Done; register new triage tasks - ([a904593](https://github.com/rsvalerio/ops/commit/a904593700da0a74f73cf86f43682c56b1818e20)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-109 tasks Done - ([e4f3ebd](https://github.com/rsvalerio/ops/commit/e4f3ebdea4b8fa35dc5e79bdf8823f553ca4b7fb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-108 tasks Done - ([5856de4](https://github.com/rsvalerio/ops/commit/5856de45e3183e7c6d28ac4fafd8b3cfa3ff3fbe)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-107 tasks Done - ([8e547b9](https://github.com/rsvalerio/ops/commit/8e547b9c5e126807348a0dc862f6ae8561fbe728)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-106 tasks Done - ([f19b978](https://github.com/rsvalerio/ops/commit/f19b978b666b6d642177ff227086940738dfd9cc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-105 tasks Done - ([2ffb86b](https://github.com/rsvalerio/ops/commit/2ffb86bc20c22041868a61f57cc174b3ee1cb82a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-104 tasks Done - ([32ff41a](https://github.com/rsvalerio/ops/commit/32ff41a79d9ec8805ed699f9fe2e4bf9ae204884)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-103 tasks Done - ([547c0c9](https://github.com/rsvalerio/ops/commit/547c0c9adc42259d2e5c9b677a7e587130d6fced)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-102 tasks Done - ([5f6eb00](https://github.com/rsvalerio/ops/commit/5f6eb001af1743427ad34bd9b70bf62bf17d181d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-101 tasks Done - ([f08501f](https://github.com/rsvalerio/ops/commit/f08501f7e6efd7009acb5a10371af1eca3cde718)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-100 tasks Done - ([d51f4c2](https://github.com/rsvalerio/ops/commit/d51f4c217a5504238faa65b430b25fc3b6f04f71)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-99 and add new triage tasks - ([096da15](https://github.com/rsvalerio/ops/commit/096da15a33d076713e9a2045c55e1e876e2273fa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-98 tasks Done - ([b740f23](https://github.com/rsvalerio/ops/commit/b740f239da4fbb9243d64c270fa91111967cecdb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-97 tasks Done - ([c474bdb](https://github.com/rsvalerio/ops/commit/c474bdb204cdfaa23d2028b54d47ff2d0a7c7369)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-95 tasks Done - ([1154d2e](https://github.com/rsvalerio/ops/commit/1154d2ecd3cec5d45c6454ff80bd12d64bcceff4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-94 tasks Done - ([6379e22](https://github.com/rsvalerio/ops/commit/6379e223dbd9e9b54ae9cdcc9062ce17c3907e1c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-93 tasks Done - ([a66ca89](https://github.com/rsvalerio/ops/commit/a66ca895ff4d40a3b5dcd6fe187af9d06cb0d20d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops**) add end-of-file-fixer and trailing-whitespace to pre-commit checks - ([09d5e3c](https://github.com/rsvalerio/ops/commit/09d5e3c7f4ea0d2cfab1411606d244a67d0eddf7)) - [@rsvalerio](https://github.com/rsvalerio)
- save code review md tasks - ([39b3930](https://github.com/rsvalerio/ops/commit/39b3930eb63af6ad2364a9c57386e3e0104855ec)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🎨 Styling
- (**docs**) add trailing newlines - ([29b0313](https://github.com/rsvalerio/ops/commit/29b03131b955d820a33ea267696ad9aedc2e8854)) - [@rsvalerio](https://github.com/rsvalerio)
- remove trailing whitespace - ([fa50b77](https://github.com/rsvalerio/ops/commit/fa50b77d4d51da256100620cb874b2856d059bf9)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.29.2](https://github.com/rsvalerio/ops/compare/19cf99389dac30a661598513cdeefffdf1a629c0..v0.29.2) - 2026-05-11
#### 🐛 Bug Fixes
- (**workspace**) wave-89 .ops.toml path/table-safety and decor (PATTERN-1 READ-5 DUP-1 ERR-5 API-1 TASK-1276 TASK-1277 TASK-1278 TASK-1292 TASK-1296 TASK-1300) - ([19cf993](https://github.com/rsvalerio/ops/commit/19cf99389dac30a661598513cdeefffdf1a629c0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**registry**) fix builtin_extensions_unknown determinism race with tempdir - ([87eba75](https://github.com/rsvalerio/ops/commit/87eba751e3d88a03c00f3d9a6de89d3c09878a94)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) wave-92 env opt-in semantics, exit-code sentinel, tools probe injection, theme loud-fail (API-1 READ-5 TEST-25 ERR-1 TASK-1290 TASK-1293 TASK-1295 TASK-1298) - ([8593142](https://github.com/rsvalerio/ops/commit/8593142fbfc6f18811b12daddce6de9d336e218c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) wave-91 hook dispatch dedup, single composite traversal, dry-run sanitisation, plan struct (DUP-1 PATTERN-1 SEC-21 API-1 FN-3 ARCH-3 PERF-1 TEST-11 TASK-1273 TASK-1274 TASK-1275 TASK-1281 TASK-1282 TASK-1283 TASK-1284 TASK-1285 TASK-1294 TASK-1299 TASK-1302) - ([b693416](https://github.com/rsvalerio/ops/commit/b693416cc7e8b129e757798f2f58080e227939e8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) wave-90 extension registry dedup, dedupe-state scoping, test scaffolding (DUP-1 DUP-2 ERR-1 ERR-5 FN-1 PATTERN-1 TEST-1 TEST-11 TEST-25 TASK-1279 TASK-1280 TASK-1286 TASK-1287 TASK-1288 TASK-1289 TASK-1291 TASK-1297 TASK-1301) - ([7a887ae](https://github.com/rsvalerio/ops/commit/7a887ae2d16749261566a2996847b7f0088a90ad)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close wave-92 tasks Done - ([95607ee](https://github.com/rsvalerio/ops/commit/95607eeada420b6a418d03652014614293c595f1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-91 tasks Done - ([191cddc](https://github.com/rsvalerio/ops/commit/191cddc5846ce971196ca0feac812d47873d3c14)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-90 tasks Done - ([f716bc9](https://github.com/rsvalerio/ops/commit/f716bc913abb4b7d57934e913225788bc404b525)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-89 tasks Done - ([e1bbfaa](https://github.com/rsvalerio/ops/commit/e1bbfaae5a1c53dcc2370b1a23e3de031773cd92)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.29.1](https://github.com/rsvalerio/ops/compare/f95511b3c342c8e81d51964f293527369722d329..v0.29.1) - 2026-05-11
#### 🐛 Bug Fixes
- (**about/manifest-cache**) drop Mutex<HashMap> on hot path and verify mtime+len (CONC-7 CONC-2 TASK-1163 TASK-1198) - ([986911d](https://github.com/rsvalerio/ops/commit/986911d329789606f59b8bb7d5948c3ef31925ec)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) reject new_command names unusable as TOML keys or clap subcommands (TASK-1272) - ([4e978ea](https://github.com/rsvalerio/ops/commit/4e978ea9a528b598c601a95b4a6d3ef1b1a2d6fc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) bound provide_via_ingestor reentry and cap validate_extra_opts pairs (CONC-2 SEC-33 TASK-1143 TASK-1241) - ([b7d1114](https://github.com/rsvalerio/ops/commit/b7d11140f3ce1824804221a4ee957fbfbc31feaf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git/provider**) drop unparseable post-redaction garbage from fallback remote_url (SEC-13 TASK-1151) - ([b3d5d77](https://github.com/rsvalerio/ops/commit/b3d5d776ea45cf552bf942e8d3a777c710b9aa42)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) use randomised temp file in upgrade_legacy_hook to avoid concurrent-install races (SEC-25 TASK-1210) - ([44a5ac3](https://github.com/rsvalerio/ops/commit/44a5ac30e955823fc7db6e466c1535465e33b14e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node/about**) scrub bare owner/repo shorthand in normalize_repo_url (SEC-14 TASK-1205) - ([c7fb986](https://github.com/rsvalerio/ops/commit/c7fb9862c6f00d92673df9682dc07134feda7a55)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) wave-77/78 command and tap hardening (CONC-3 CONC-6 CONC-7 SEC-23 ARCH-9 TASK-1126 TASK-1137 TASK-1140 TASK-1176 TASK-1177 TASK-1229) - ([cf5f73d](https://github.com/rsvalerio/ops/commit/cf5f73d9df1ac828b8b8f995d67004ab826f2811)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/about**) coverage cache key and reentrancy, units case folding (ARCH-9 CONC-2 CONC-7 CONC-1 TASK-1144 TASK-1155 TASK-1193 TASK-1249) - ([9d5590e](https://github.com/rsvalerio/ops/commit/9d5590e51075193ffa2f1101a304175831caa25f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/cargo-toml**) reject parent-traversed members in find_workspace_root_with_depth (SEC-25 TASK-1204) - ([bb52fbd](https://github.com/rsvalerio/ops/commit/bb52fbd9d74dbdc4ff49cf386a37c50fcac64942)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/metadata**) cap query_metadata_raw before materialising and reject absolute member paths (SEC-33 SEC-14 TASK-1194 TASK-1246) - ([8c98e01](https://github.com/rsvalerio/ops/commit/8c98e012aa413dfbd3bf639c42c1f211ccb35bf2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/tools**) tighten validate_cargo_tool_arg toolchain component check (SEC-13 TASK-1199) - ([64da056](https://github.com/rsvalerio/ops/commit/64da0564f1f2aee15a163098ddc1c50416d50d22)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-87 parser pattern bugs URLs/Go/Pnpm/manifests (PATTERN-1 TASK-1164 TASK-1168 TASK-1178 TASK-1208 TASK-1212 TASK-1216 TASK-1222 TASK-1236 TASK-1237 TASK-1239 TASK-1245 TASK-1255) - ([b653058](https://github.com/rsvalerio/ops/commit/b6530580142488ed402016e243f3f9cb4caa8997)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-86 API/public-surface stability and trait erasure (API-2 API-9 TRAIT-9 TASK-1135 TASK-1141 TASK-1169 TASK-1179 TASK-1196 TASK-1200 TASK-1227 TASK-1233 TASK-1256) - ([6fa1c93](https://github.com/rsvalerio/ops/commit/6fa1c93f1fd81c752a7dbe36acd31e9175e04a7f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-85 config/init/lock error handling (ERR-1 ERR-5 TASK-1131 TASK-1134 TASK-1139 TASK-1148 TASK-1150 TASK-1170 TASK-1174 TASK-1181 TASK-1182 TASK-1189 TASK-1214 TASK-1221 TASK-1224 TASK-1231 TASK-1234 TASK-1242) - ([fa63152](https://github.com/rsvalerio/ops/commit/fa63152e81415e82758a1f13843a2cc965fe37ca)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-84 parser/git-IO error reporting fidelity (ERR-1 ERR-2 READ-2 TASK-1167 TASK-1197 TASK-1202 TASK-1203 TASK-1209 TASK-1211 TASK-1213 TASK-1215 TASK-1244 TASK-1252 TASK-1253 TASK-1254) - ([01d4f4b](https://github.com/rsvalerio/ops/commit/01d4f4befdfe6ef34fdc55cfa6d8d596b1e6b26b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-88 display-width alignment and runtime-kind threshold (ASYNC-7 READ-5 PERF-3) - ([a016411](https://github.com/rsvalerio/ops/commit/a016411a66936487c8eeeef988358c12a836ec3c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-76 log injection and control-byte sanitisation sweep - ([f95511b](https://github.com/rsvalerio/ops/commit/f95511b3c342c8e81d51964f293527369722d329)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**workspace**) wave-80 allocation hot-path and LRU-eviction sweep (PERF-1 PERF-3 READ-5) - ([ac66ab6](https://github.com/rsvalerio/ops/commit/ac66ab63bade762f7e8385665dbc5f6a0d0c930a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-79 env-cache and allocation hot-path sweep (PERF-1 PERF-3 ARCH-9 READ-5) - ([e9b9b07](https://github.com/rsvalerio/ops/commit/e9b9b07978311d631285028ba1c0f89016a10190)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**tools**) pass explicit timeout to probe wrapper instead of mutating OPS_SUBPROCESS_TIMEOUT_SECS - ([cddbb7d](https://github.com/rsvalerio/ops/commit/cddbb7df0534f5341e8ebb57ae78f2e8e45284ef)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-83 determinism & isolation (TEST-15 TEST-17 TEST-18 TEST-25) - ([74dff91](https://github.com/rsvalerio/ops/commit/74dff9199c341ba852730ce152b5894073036314)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**workspace**) wave-82 de-duplication & shared utilities (DUP-1 DUP-3 TEST-12) - ([88f5971](https://github.com/rsvalerio/ops/commit/88f5971e431eb419f1378b377f6f4d9ce7c47bf7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) wave-81 large-file decomposition (ARCH-1 ARCH-5 FN-1) - ([74e7a46](https://github.com/rsvalerio/ops/commit/74e7a46fb15bbb817d2f08013049012f30009db9)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add wave-89..92 triage tasks and wave parent tasks - ([3a94783](https://github.com/rsvalerio/ops/commit/3a9478319a3eb335672134019dcd15a74c9a9e6f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-87 tasks Done - ([1bfe7e6](https://github.com/rsvalerio/ops/commit/1bfe7e600c0a49924547c477324006bf88a9b40f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-86 tasks Done - ([6937a6d](https://github.com/rsvalerio/ops/commit/6937a6df8487f47047cd7e9d8430ab0da0acaf59)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-85 tasks Done - ([2506a04](https://github.com/rsvalerio/ops/commit/2506a04f6674a8558042f90ee100e8e3c63285d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-84 tasks Done - ([a628036](https://github.com/rsvalerio/ops/commit/a62803653484f62290b3f7b414c297a14197316a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-83 tasks Done - ([f151130](https://github.com/rsvalerio/ops/commit/f1511300108cb328e2e25c77d3fe6e9ca6722fbc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-82 tasks Done - ([e60d706](https://github.com/rsvalerio/ops/commit/e60d706febfa079246cde2df42921f9d19581b36)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-77 and wave-78 tasks Done - ([2f3813a](https://github.com/rsvalerio/ops/commit/2f3813ab8f04ecac4c15a2a6c64f0ac682c83cc5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave-76 tasks Done and ingest new triage findings - ([b742ae0](https://github.com/rsvalerio/ops/commit/b742ae09f2ccbeb9db5dbf5cc1e955ad6685ab1e)) - [@rsvalerio](https://github.com/rsvalerio)
- cleanup tasks - ([a30f457](https://github.com/rsvalerio/ops/commit/a30f4574f1230dfcfe04edf2629848941d13c45c)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.29.0](https://github.com/rsvalerio/ops/compare/c25e50ef987f6dc1f82a45ffb6e8099a8f5afae1..v0.29.0) - 2026-05-08
#### 🚀 Features
- (**extension**) emit tracing::debug breadcrumb on DataRegistry::register duplicate drop (API-9 TASK-1067) - ([68c3df5](https://github.com/rsvalerio/ops/commit/68c3df5607d9549c81c4e138583125dddfe2f338)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### 🐛 Bug Fixes
- (**about**) ratio-based perf tests, ellipsis on wrap_text truncation, LRU eviction in ArcTextCache (TEST-15 PATTERN-1 ARCH-1 TASK-1044 TASK-1105 TASK-1106) - ([94d53f8](https://github.com/rsvalerio/ops/commit/94d53f8d4ffd6e9d11a507239441b51a6df5f438)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**about**) hold cache lock across file read to preserve Arc dedup (CONC-1 TASK-1051) - ([c25e50e](https://github.com/rsvalerio/ops/commit/c25e50ef987f6dc1f82a45ffb6e8099a8f5afae1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about/identity**) reject non-UTF-8 cwd in build_identity_value (ERR-1 TASK-1103) - ([8ec70b7](https://github.com/rsvalerio/ops/commit/8ec70b7f13273b957198dbceaaffdaa0b851c39c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**about/text_util**) preserve 1-char separator in pad_header overflow case (PATTERN-1 TASK-1115) - ([105d64b](https://github.com/rsvalerio/ops/commit/105d64b3a716e91d553e9cd8b7317104eb22716a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**about/workspace**) reject multi-segment globs and recover symlinked-root strip_prefix drop (PATTERN-1 ERR-1 TASK-1069 TASK-1070) - ([f5c8d88](https://github.com/rsvalerio/ops/commit/f5c8d880e044fbdb90000ea2e4ec18c7926d0d37)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**about/workspace**) reject ../ traversal in non-glob workspace member values (PATTERN-1 TASK-1071) - ([f789f89](https://github.com/rsvalerio/ops/commit/f789f89fcfccbf9d49ea85f639149f2e0ea719a2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**about/workspace**) fail closed on multi-* exclude patterns in matches_exclude (PATTERN-1 TASK-1052) - ([2a7c3a3](https://github.com/rsvalerio/ops/commit/2a7c3a314ceb43025d82b7f71e23dbb4b583aae7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cargo-update**) token-aware index-line filter and arrow-drift warn test (PATTERN-1 TEST-1 TASK-1054 TASK-1077) - ([222d00e](https://github.com/rsvalerio/ops/commit/222d00e8ea6c8ec6b4d4a699563452b746dae6b7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cargo-update**) require whitespace boundary after known verbs in parse_action_line (PATTERN-1 TASK-1030) - ([03b9434](https://github.com/rsvalerio/ops/commit/03b9434649706d6276269c287d8e1fa78568242e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cargo-update**) bound strip_ansi CSI scan, preserve bytes on truncation (PATTERN-1 TASK-1028) - ([39ccc9d](https://github.com/rsvalerio/ops/commit/39ccc9df4b34e354560dcc82988466d4de3dba12)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cli/init**) capture cwd once and use absolute path for both read and write (PATTERN-1 TASK-1066) - ([fdd3dc9](https://github.com/rsvalerio/ops/commit/fdd3dc9cd6c3bd4259c989dd8ddbb0ba997398b0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cli/init**) warn on parent open/fsync failures, mirroring atomic_write (ERR-1 TASK-1096) - ([f3a27e3](https://github.com/rsvalerio/ops/commit/f3a27e3ed98ce423c224e6b17a1147ec23970419)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cli/registry**) deterministic builtin_extensions order via BTreeMap (PATTERN-1 TASK-1087) - ([4c1b3d0](https://github.com/rsvalerio/ops/commit/4c1b3d0bf74eff9cce98fc9285db65bd1e14ff1c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cli/registry**) warn on duplicate compiled-in extension config_name in builtin_extensions (PATTERN-1 TASK-1088) - ([24efa1a](https://github.com/rsvalerio/ops/commit/24efa1aeb6f7259d576fc976c28c72f049f0cf2f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cli/run**) bail when merge_plan receives empty names slice (PATTERN-1 TASK-1091) - ([14b2dc4](https://github.com/rsvalerio/ops/commit/14b2dc4699503142a56b5e6b98e3447068a9c890)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/config**) chmod temp file after creation so umask cannot widen ACL (SEC-25 TASK-1086) - ([9db024b](https://github.com/rsvalerio/ops/commit/9db024b13a1f67cbb3b3f1b3aaa96ccb753b986e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/config**) fsync cwd parent for bare-filename paths in atomic_write (ERR-1 TASK-1040) - ([52670bb](https://github.com/rsvalerio/ops/commit/52670bbc947807fa6212dd41ed717d710c7eebed)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/output**) strip bare CR in format_error_tail and replace flaky wall-clock test (PATTERN-1 TEST-15 TASK-1094 TASK-1029) - ([c72862e](https://github.com/rsvalerio/ops/commit/c72862e4faa541451681ae2b7cf1186f3b32cd2d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/subprocess**) cap run_with_timeout drain buffers via OPS_OUTPUT_BYTE_CAP (SEC-33 TASK-1050) - ([58c0c6a](https://github.com/rsvalerio/ops/commit/58c0c6a3bc61c02b0ece528b36000ccff127745d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**deps**) bail on cargo-edit header drift in parse_upgrade_table (PATTERN-1 TASK-1074) - ([0f96f83](https://github.com/rsvalerio/ops/commit/0f96f835210407823e0625ff140835a7c753e6e6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**deps**) case-insensitive parse_upgrade_table header + distinct unknown-severity bucket in bans summary (ERR-1 PATTERN-1 TASK-1026 TASK-1041) - ([8bfc70f](https://github.com/rsvalerio/ops/commit/8bfc70f9eeaa2b49866428da728d3e525fa6c990)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**duckdb**) COALESCE NULL loc_pct in query_project_languages so empty result returns Ok (ERR-1 TASK-1116) - ([d5c6199](https://github.com/rsvalerio/ops/commit/d5c61997f3e398314345abe21dd491a4472b2fb2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**duckdb/ingest**) drop OsStr::from_encoded_bytes_unchecked and document ingest-mutex/query_fn lifetime (UNSAFE-1 CONC-2 TASK-1104 TASK-1073) - ([4398476](https://github.com/rsvalerio/ops/commit/439847661613634eb10d136ad697d5238dde3ba9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**git**) remove orphan #[test] and reattach doc comment in config.rs tests (TEST-1 TASK-1108) - ([495e1e6](https://github.com/rsvalerio/ops/commit/495e1e6c0d262336a91400a1c57f92a549c38db0)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**git/config**) drop remote URL containing ASCII control bytes in RedactedUrl (SEC-2 TASK-1102) - ([7200d21](https://github.com/rsvalerio/ops/commit/7200d215e1429734ab13f456f0cdfd391f7f6049)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**go/about**) require whitespace/start-of-line before // in go.mod strip_line_comment (PATTERN-1 TASK-1107) - ([3ee5e35](https://github.com/rsvalerio/ops/commit/3ee5e35298b8a2aea4b02f030260d8f51b73627c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**go/about**) use "." sentinel for single-mod ProjectUnit path (PATTERN-1 TASK-1085) - ([ab4c0ab](https://github.com/rsvalerio/ops/commit/ab4c0abc2bc08c44bab15fc29b40d750bd91fa62)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**go/about**) out-of-tree detection by first path component, not starts_with("..") (PATTERN-1 TASK-1027) - ([fdfedf0](https://github.com/rsvalerio/ops/commit/fdfedf00c2a27dd9738f0fd670af6719f66c8bb2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**hook-common**) skip shell-comment lines in has_legacy_marker scan (PATTERN-1 TASK-1072) - ([4f10189](https://github.com/rsvalerio/ops/commit/4f10189b42fa0a7a1e6782cc767e35657d179093)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**hook-common**) self-heal stale .ops-tmp on AlreadyExists in upgrade_legacy_hook (ERR-1 TASK-1113) - ([ab0def8](https://github.com/rsvalerio/ops/commit/ab0def836fe112f72c73216898471932f3f95262)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**java/about**) backslash-aware extract_quoted/extract_quoted_list in gradle lexer (PATTERN-1 TASK-1047) - ([28fb252](https://github.com/rsvalerio/ops/commit/28fb252de8bf9104a683448221e5374f04de5a90)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**java/about**) re-process post-> remainder on multi-line pom <project> opener (PATTERN-1 TASK-1022) - ([1cbbff0](https://github.com/rsvalerio/ops/commit/1cbbff0a9e5945cd66bde666e140a824a78c927e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**metadata**) warn-on-duplicate first-write-wins in package_index_by_name (PATTERN-1 TASK-1019) - ([6068b52](https://github.com/rsvalerio/ops/commit/6068b5286b965587d73850a5266dce0cd24dae28)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**metadata**) warn and keep first-seen on duplicate package ids in package_index_by_id (PATTERN-1 TASK-1100) - ([70dd821](https://github.com/rsvalerio/ops/commit/70dd821e3a29c40532bb088424a3985828751595)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**metadata**) warn when metadata_raw has multiple workspace_root rows (ERR-1 TASK-1043) - ([453c53d](https://github.com/rsvalerio/ops/commit/453c53d2c3e3c19fd1613334226611b6c10f99ca)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**metadata**) cap query_metadata_raw payload via OPS_METADATA_MAX_BYTES (ERR-1 TASK-1034) - ([43e1fe9](https://github.com/rsvalerio/ops/commit/43e1fe9f58ff59bc33e6d9b7cabe550169128048)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**metadata,test-coverage,duckdb**) bundle of metadata/coverage hardening (ERR-1 PATTERN-1 TASK-1021 TASK-1056 TASK-1057 TASK-1059 TASK-1075 TASK-1099) - ([a19b77f](https://github.com/rsvalerio/ops/commit/a19b77f9148c4408a8d4deb28be6e24d47a2f797)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**node/about**) scrub .. segments in normalize_repo_url shorthand and git schemes (SEC-14 TASK-1111) - ([2a8501b](https://github.com/rsvalerio/ops/commit/2a8501bc949e205f9ede3d1214b3561a56c73432)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**node/about**) strip CR/LF/control chars from normalize_repo_url input (SEC-2 TASK-1080) - ([244c162](https://github.com/rsvalerio/ops/commit/244c162600c6864d0e7bfe0effbbc9c42aa02e4b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**node/about**) quote-aware splitter for parse_pnpm_workspace_yaml inline list (PATTERN-1 TASK-1084) - ([8879e21](https://github.com/rsvalerio/ops/commit/8879e2139417fefbba135665d254079557f462b6)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**node/about**) unknown packageManager labels fall through to lockfile probe (PATTERN-1 TASK-1083) - ([620e6cd](https://github.com/rsvalerio/ops/commit/620e6cdacde241b003bf3d3a9b12656d747c30cb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**node/about**) rewrite bare owner/repo npm shorthand to https://github.com URL (PATTERN-1 TASK-1060) - ([b43bdc3](https://github.com/rsvalerio/ops/commit/b43bdc36fef8164fadb53231d90ccff6295bebee)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**node/about**) strip YAML trailing comments in parse_pnpm_workspace_yaml list items (PATTERN-1 TASK-1061) - ([abf4af1](https://github.com/rsvalerio/ops/commit/abf4af1f1248b4982ddaa2880da5655332f9281f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**node/about**) rewrite git+git:// to https:// in normalize_repo_url (PATTERN-1 TASK-1049) - ([56299dd](https://github.com/rsvalerio/ops/commit/56299ddd6592a0395117fb1c6fd69a93bcf09207)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**python/about**) warn and keep first-seen on collapsed duplicate keys in normalize_urls (PATTERN-1 TASK-1110) - ([dd35052](https://github.com/rsvalerio/ops/commit/dd35052bed7ac1d2f9faba8fd076b3101e9ebba8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**python/about**) drop documentation from pyproject homepage candidates (PATTERN-1 TASK-1062) - ([8e9cffc](https://github.com/rsvalerio/ops/commit/8e9cffcb10b5326b295736c745c8bdb7ea8a9f07)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/build**) bound workspace canonicalize cache and fold onto CommandRunner (CONC-7 TASK-1063) - ([3ec66fc](https://github.com/rsvalerio/ops/commit/3ec66fc452e987193cc13c2ba3514a8e7ad59683)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/data**) collapse data cache onto persistent Context (ARCH-9 TASK-0993) - ([607546d](https://github.com/rsvalerio/ops/commit/607546d8108551d48d57eaaeb3e249ba8e191a7f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/display**) route duplicate plan command ids to distinct progress bars via consume queue (PATTERN-1 TASK-1109) - ([9c8018a](https://github.com/rsvalerio/ops/commit/9c8018af3b0d116cff5b715692d1d385293ad150)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/exec**) own pipe-drain tasks via local JoinSet so parent abort cancels them (CONC-9 TASK-1064) - ([cac4078](https://github.com/rsvalerio/ops/commit/cac40785f4c825537dba74d2523c413d06ba62d9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/parallel**) distinguish Ok(0) and Err(_) in resolve_env_usize warn (ERR-1 TASK-1092) - ([0ba5c61](https://github.com/rsvalerio/ops/commit/0ba5c613329eae9a341fe075fb605aedb6a29dc4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/resolve**) fall through to non-config alias map for orphan config alias (ERR-1 TASK-1089) - ([1dd479b](https://github.com/rsvalerio/ops/commit/1dd479becbcdb9fd6dbfdf981472052a05e9a88b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**rust/about**) wrap cached manifest in LoadedManifest to preserve original glob spec (ERR-1 TASK-1076) - ([b1f328c](https://github.com/rsvalerio/ops/commit/b1f328c72b8c2a41e4fedaea82f0b28ab79b1bf3)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**rust/about**) dedup resolved_workspace_members to prevent double-count (PATTERN-1 TASK-1042) - ([3bb9542](https://github.com/rsvalerio/ops/commit/3bb954206bd9f8e5d846f30e2dfc826b9cc8b19c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**rust/about**) typed_manifest_cache evicts true LRU victim, not arbitrary HashMap entry (CONC-2 TASK-1023) - ([a16436e](https://github.com/rsvalerio/ops/commit/a16436ecea19096c942a97ac31108b2d2275754e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**terraform/about**) match .tf extension case-insensitively in fallback walk (PATTERN-1 TASK-1025) - ([032e4b7](https://github.com/rsvalerio/ops/commit/032e4b7b4e0fdc3a4ee7c455e03c36722a22ed49)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**terraform/about**) strip HCL block comments before extracting required_version (PATTERN-1 TASK-1020) - ([cb4e424](https://github.com/rsvalerio/ops/commit/cb4e4243cf7f045e1879ed813f520f99d887e4af)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**terraform/about**) log non-NotFound read_dir + per-entry IO errors in count_local_modules (ERR-1 TASK-1018) - ([0390c25](https://github.com/rsvalerio/ops/commit/0390c25724195395b2197a1db3068a47dea43669)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tests**) remove orphan workspace-root tests/integration.rs (DUP-1 TASK-1024) - ([61d310b](https://github.com/rsvalerio/ops/commit/61d310b8536df51d6d51e8224edaeae0e659ca0d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tools**) reject only rustup diagnostic prefixes in parse_active_toolchain (PATTERN-1 TASK-1078) - ([23b9ff1](https://github.com/rsvalerio/ops/commit/23b9ff1de3d93c083a151272ff449bf39de4630b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tools**) route stderr snippets through byte-bounded format_error_tail in probe (ERR-1 TASK-1032) - ([c75bcf1](https://github.com/rsvalerio/ops/commit/c75bcf17d81dd470e7d7e4292bf6c0f303f33916)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tools/install**) name both package and bin in cargo install failure breadcrumb (ERR-2 TASK-1048) - ([3050694](https://github.com/rsvalerio/ops/commit/3050694c45537d4efadc4de0ed084e74db2cf8a1)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tools/install**) prefer rustup component over cargo install when both set (ERR-2 TASK-1038) - ([6c0f9a0](https://github.com/rsvalerio/ops/commit/6c0f9a056f84888e6816a701c83cb416dab6c44d)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tools/probe**) exclude cargo built-in subcommands from is_in_cargo_list (PATTERN-1 TASK-1101) - ([9ac19a6](https://github.com/rsvalerio/ops/commit/9ac19a6f4420c8957f2e4f82199efb1cb5988868)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### ⚡ Performance
- (**about**) deserialize from &Value via Deserialize::deserialize, avoiding Arc clone (PERF-3 TASK-1117) - ([410020f](https://github.com/rsvalerio/ops/commit/410020f6e58fab6447a99631cca32d4d3e15d571)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/text**) cache manifest_max_bytes behind OnceLock (PERF-3 TASK-1055) - ([a554e42](https://github.com/rsvalerio/ops/commit/a554e424e087f7ed0c5a747600acff7a3cf42dac)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**deps**) replace per-row to_ascii_lowercase alloc with byte-window scan in categorize_upgrades (PERF-3 TASK-1112) - ([5dbdeda](https://github.com/rsvalerio/ops/commit/5dbdeda1fb6a06da733a8833378b5b6b870f181b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/build**) double-checked locking in canonical_workspace_cached (PERF-3 TASK-1095) - ([e315815](https://github.com/rsvalerio/ops/commit/e31581570ed5b80b00fa16641b3060c7916fc873)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/secrets**) replace per-key to_lowercase alloc with byte-level case-fold (PERF-3 TASK-1053) - ([e30fb50](https://github.com/rsvalerio/ops/commit/e30fb50b734603b53ddb1259a9c591390d3e81d5)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**rust/about**) memoize query_project_coverage across identity and coverage providers (DUP-1 TASK-1079) - ([0c46b3d](https://github.com/rsvalerio/ops/commit/0c46b3dd256c9fcca4f518460e4bb833f0d108a2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**theme**) cache ConfigurableTheme left_pad_str at construction (PERF-3 TASK-1035) - ([fe83b18](https://github.com/rsvalerio/ops/commit/fe83b180f7f49303dcd28b1aa8b4190250c76380)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tools**) cache PATH binary set in collect_tools instead of per-tool walks (PERF-3 TASK-1046) - ([cd0e779](https://github.com/rsvalerio/ops/commit/cd0e7798fb41d43336cdd7e0f50aead4a2ec5f6f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### 📚 Documentation
- (**cargo-toml**) document symlink threat model on find_workspace_root (PATTERN-1 TASK-1036) - ([731d19c](https://github.com/rsvalerio/ops/commit/731d19c4cf6c01939e8b62bef40952e07024af12)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/config**) document global_config_path precedence and LOAD_CONFIG_CALL_COUNT serial-test contract (PATTERN-1 CONC-7 TASK-1090 TASK-1093) - ([0d3738c](https://github.com/rsvalerio/ops/commit/0d3738c95efd3635559243a33f7fc7401ad1d92f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/expand**) document TMPDIR_DISPLAY process-lifetime cache contract (READ-5 TASK-1068) - ([aa366d6](https://github.com/rsvalerio/ops/commit/aa366d65f191ba0e8a06f6e5ee48d55fea725a2a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**hook-common**) document fail_fast=true policy in ensure_config_command (PATTERN-1 TASK-1114) - ([f2f634c](https://github.com/rsvalerio/ops/commit/f2f634ccfc4dc2c4e0b1c9d87ec2e5001a56703f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/results**) correct OUTPUT_BYTE_CAP doc to usize, surface usize::MAX in warn (READ-4 TASK-1058) - ([91c4f21](https://github.com/rsvalerio/ops/commit/91c4f2104811214dbb02323c8ec27dded5065333)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### 🧪 Testing
- (**cli**) assert secret absent in dry-run, disambiguate invalid-ops_d failure (TEST-12 TASK-1081 TASK-1082) - ([d874410](https://github.com/rsvalerio/ops/commit/d8744100b2441a650c47b80b8ebf47f370301650)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core**) pin TMPDIR Arc identity in from_env_amortises_tmpdir via Arc::ptr_eq (TEST-11 TASK-1037) - ([8cd3ed1](https://github.com/rsvalerio/ops/commit/8cd3ed197c236ff3ba2dabc4bcbe43c12a6b6a4f)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**git**) add missing #[test] on origin_section_present_but_no_url_returns_none (TEST-1 TASK-1016) - ([8db4298](https://github.com/rsvalerio/ops/commit/8db429886a63af430acfa01c71cdc0ca3b7d6808)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**runner/secrets**) replace wall-clock budget with byte-count cap proxy (TEST-15 TASK-1098) - ([1438433](https://github.com/rsvalerio/ops/commit/1438433894d916707f445d4d01de9ac7b03b819c)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### 🔧 Build System
- (**workspace**) centralize comfy-table/terminal_size/shellexpand/wait-timeout in [workspace.dependencies] (ARCH-11 TASK-1039) - ([52c3947](https://github.com/rsvalerio/ops/commit/52c3947c8dbfcf9a63e39cfedc8012dab01e57bc)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### 🚜 Refactoring
- (**cli/extension_cmd**) extract description_col helper to dedup column lookup (DUP-3 TASK-1118) - ([0b4766d](https://github.com/rsvalerio/ops/commit/0b4766d4de0cebbed01b62df4208a5392f6e198e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**cli/registry**) rename seed_owners to snapshot_initial_owners and clarify docs (PATTERN-1 TASK-1097) - ([715f545](https://github.com/rsvalerio/ops/commit/715f545512d773f7a4ebb9366c22a69652db2521)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/project_identity**) replace .clone().filter() with .as_ref().filter().cloned() (OWN-8 TASK-1119) - ([ba86e54](https://github.com/rsvalerio/ops/commit/ba86e54b94a7d176d7e736cefddd64cad572a0e4)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**core/ui**) extract emit_to<W> writer-generic helper, route tests through it (DUP-1 TASK-1031) - ([2277f15](https://github.com/rsvalerio/ops/commit/2277f15aba457ee50401f13834e15e941908fb87)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**deps**) route interpret_deny_result through truncate_for_log helper (DUP-1 TASK-1045) - ([b5f9bf6](https://github.com/rsvalerio/ops/commit/b5f9bf6a93f2b075fe1d27bbabf71bcfe3d5de0a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
- (**tfplan**) decouple --no-color preference from TTY detection in plan pipeline (PATTERN-1 TASK-1017) - ([c9bee9e](https://github.com/rsvalerio/ops/commit/c9bee9efaa232b1aeab3460d4cb0723bc02231ff)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)
#### ⚙️ Miscellaneous
- (**backlog**) mark TASK-1024 Done - ([68eb8ac](https://github.com/rsvalerio/ops/commit/68eb8ac0d81b05f0fba304c1fdccd5a7633e1b2a)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.7 (1M context)

- - -

## [v0.28.0](https://github.com/rsvalerio/ops/compare/94f03bc5538e87e2f006594c9c49110805ef70f8..v0.28.0) - 2026-05-07
#### 🚀 Features
- (**git/config**) add breadcrumb when origin section has no extractable url (ERR-7 TASK-0966) - ([f876c69](https://github.com/rsvalerio/ops/commit/f876c692c62c05a35358ab9a2f930b2ce0b41cb6)) - [@rsvalerio](https://github.com/rsvalerio)
- expose find_workspace_root_with_depth + MAX_ANCESTOR_DEPTH (ARCH-2 TASK-0963) - ([5068db6](https://github.com/rsvalerio/ops/commit/5068db6bfd624979328f0b9cde0b0580dd3c323d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about**) use Debug for io::Error tracing fields to prevent log injection (ERR-7 TASK-0999) - ([1617adc](https://github.com/rsvalerio/ops/commit/1617adcffd52e855fa4495d38a225c80c30bbbf1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about/text_util**) pad_to_width_plain delegates to display_width (PERF-3 TASK-1001) - ([cd0f906](https://github.com/rsvalerio/ops/commit/cd0f90600226356e1867b4d6606e337c45b46dfb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) sort available-extensions list in unknown-extension error (PATTERN-1 TASK-0990) - ([4a34d07](https://github.com/rsvalerio/ops/commit/4a34d074b6ea8f1f0a64dc32c31778c95f496d15)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config/loader**) use Debug for path tracing fields to prevent log injection (ERR-7 TASK-0965) - ([a846694](https://github.com/rsvalerio/ops/commit/a8466949f584bb86febb49301c12f0f0deaa983f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/style**) gate ANSI helpers on TTY and NO_COLOR (READ-9 TASK-0950) - ([ab99e9e](https://github.com/rsvalerio/ops/commit/ab99e9e21fc119d1cd891a908233c4016dc1fa9d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) scope create_ingest_dir 0o700 to leaf; restrict validate_path_chars to ASCII (SEC-25 TASK-1000, READ-5 TASK-1002) - ([447513c](https://github.com/rsvalerio/ops/commit/447513c365ae1da5e4cf2a5de8f39c64f20804b6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb/ingestor**) rename JSON to .done before unlink for crash-safe cleanup (ARCH-2 TASK-1008) - ([6a0ef98](https://github.com/rsvalerio/ops/commit/6a0ef986c2a592463f618b7acf6205ddc6dac906)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb/ingestor**) log debug on NotFound JSON during cleanup_artifacts (ARCH-2 TASK-1005) - ([345ead7](https://github.com/rsvalerio/ops/commit/345ead74e58ecaa90badec8dc007eb953889732a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git/config**) typed SectionHeaderError so malformed remote sections log a reason (READ-5 TASK-1006) - ([a639d89](https://github.com/rsvalerio/ops/commit/a639d896a674bb5b6da5fe1f9ee3ecb23b14fa95)) - [@rsvalerio](https://github.com/rsvalerio)
- (**go**) tighten looks_like_module_version to numeric MAJOR.MINOR (PATTERN-1 TASK-0976) - ([db2ba43](https://github.com/rsvalerio/ops/commit/db2ba43216637ba80ae3e0574825cd402e9703bf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**go/about**) is_block_opener accepts trailing inline comment (PATTERN-1 TASK-0994) - ([6ceafb9](https://github.com/rsvalerio/ops/commit/6ceafb98e86f072866beb0cfba5ad2c94160f614)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common/git**) emit breadcrumbs on canonicalize failure in gitdir resolution (ERR-1 TASK-1004) - ([f818d0a](https://github.com/rsvalerio/ops/commit/f818d0a6a1eaeb822d16c4e821e809e433279510)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python**) wrap email-only authors in angle brackets to match node format_person (ERR-2 TASK-0980) - ([5dc92c7](https://github.com/rsvalerio/ops/commit/5dc92c753736b91d7dbe6c206e4d5da7a39d65a6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python**) include manifest path in pyproject parse warns (ERR-7 TASK-0974) - ([cd2228b](https://github.com/rsvalerio/ops/commit/cd2228bd76075aeeafc68ed85ca896463a8e998d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) output_byte_cap peak warning reuses clamped OPS_MAX_PARALLEL (PERF-3 TASK-0995) - ([768e7d4](https://github.com/rsvalerio/ops/commit/768e7d47f5e89093666cd8a6311ba0c488a63c1b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/parallel**) count terminal events per id so duplicates pair correctly (PATTERN-1 TASK-0997) - ([052eb7e](https://github.com/rsvalerio/ops/commit/052eb7ee9185974482636ce978ab2e1517bb1501)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/about**) short-circuit non-UTF-8 cwd in coverage provider (READ-5 TASK-0986) - ([76a4922](https://github.com/rsvalerio/ops/commit/76a492209987d8cf5eb2726ca0cd1fc47d3312a7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/cargo-toml**) find_workspace_root surfaces EACCES instead of treating as missing (ERR-1 TASK-0988) - ([0045d75](https://github.com/rsvalerio/ops/commit/0045d7513a5a94b622d2c3c21f8b7c7054126309)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/deps**) clamp separator slices to char boundaries; surface non-JSON deny stderr (ERR-1 TASK-0960, TASK-0958) - ([11a7dbd](https://github.com/rsvalerio/ops/commit/11a7dbd515d81d3315278681713c1e45c8ae708a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/metadata**) compare manifest paths by component; retain path intra-workspace deps (PATTERN-1 TASK-0952, TASK-0982) - ([873e6c7](https://github.com/rsvalerio/ops/commit/873e6c7eca4cd54d131eb84503f100b0cb3570a0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/test-coverage**) flatten_coverage_json drops rows with missing filename (ERR-1 TASK-0984) - ([76954b9](https://github.com/rsvalerio/ops/commit/76954b971cf0f79b461832d34c6a85fb0a0c3636)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools/probe**) use Debug for subprocess stderr fields to prevent log injection (ERR-7 TASK-0979) - ([432d7b8](https://github.com/rsvalerio/ops/commit/432d7b82f9d63239c85080a9d0e480450a3bac59)) - [@rsvalerio](https://github.com/rsvalerio)
- sanitise untrusted strings in tracing breadcrumbs and ui::emit (wave 70) - ([187fefc](https://github.com/rsvalerio/ops/commit/187fefccfdde568d7789ec059b130eb5b81bed15)) - [@rsvalerio](https://github.com/rsvalerio)
- drop whitespace-only URLs in pyproject pick_url (ERR-2 TASK-0964) - ([83841ca](https://github.com/rsvalerio/ops/commit/83841ca2f084dfc4de3a0bf5ec83f96aee3ca8ee)) - [@rsvalerio](https://github.com/rsvalerio)
- emit warn on every typed_manifest_cache poison recovery (ARCH-2 TASK-0962) - ([30fc6c3](https://github.com/rsvalerio/ops/commit/30fc6c378d1b519e38080639fb843de11bc2e00c)) - [@rsvalerio](https://github.com/rsvalerio)
- keep keywords/categories Inherited when workspace declares no value (PATTERN-1 TASK-0961) - ([bc36f70](https://github.com/rsvalerio/ops/commit/bc36f707f4d5d1f2c44a74e2a95fac0cea3bc7f8)) - [@rsvalerio](https://github.com/rsvalerio)
- clamp negative per-crate i64 values to 0 with warn (ERR-1 TASK-0959) - ([1990de6](https://github.com/rsvalerio/ops/commit/1990de6cd67963ac63dc84978a4af629b90c629a)) - [@rsvalerio](https://github.com/rsvalerio)
- reject trailing tokens in cargo-update Adding/Removing lines (ERR-1 TASK-0949) - ([1ce6a17](https://github.com/rsvalerio/ops/commit/1ce6a17046746e0db9dfa02c3a4869fe40adf1d4)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**duckdb**) ingest_mutex_for keyed by &'static str to eliminate per-call alloc (PERF-3 TASK-1007) - ([15b8f91](https://github.com/rsvalerio/ops/commit/15b8f91057608667422cb74447bc6226fd9133d9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python/about**) normalise URL keys once per extract_urls (PERF-3 TASK-0991) - ([429e37f](https://github.com/rsvalerio/ops/commit/429e37f9b0f6e1138b95a15e1d1877ca79f20ce3)) - [@rsvalerio](https://github.com/rsvalerio)
- pre-size read_optional_text buffer from file metadata (PERF-1 TASK-0971) - ([4a04566](https://github.com/rsvalerio/ops/commit/4a04566cefac6681d0bd93c8d490208eb76848aa)) - [@rsvalerio](https://github.com/rsvalerio)
- return Cow from cargo-update strip_ansi to skip alloc on common path (PERF-3 TASK-0970) - ([e654b2c](https://github.com/rsvalerio/ops/commit/e654b2c214587f8adc91a4476cb44ffe48df76a3)) - [@rsvalerio](https://github.com/rsvalerio)
- build per-crate placeholders without intermediate Vec (PERF-3 TASK-0968) - ([72bf4a0](https://github.com/rsvalerio/ops/commit/72bf4a08d6d0272cceaf675c1f6a6cbf299f0626)) - [@rsvalerio](https://github.com/rsvalerio)
- cache TMPDIR as Arc<str> in Variables::from_env (PERF-3 TASK-0967) - ([95aca2f](https://github.com/rsvalerio/ops/commit/95aca2fa59c96a8e52c9a3c4e9f97ae7d68267ca)) - [@rsvalerio](https://github.com/rsvalerio)
- avoid per-line String alloc in ProgressState::record_stderr (PERF-3 TASK-0948) - ([94f03bc](https://github.com/rsvalerio/ops/commit/94f03bc5538e87e2f006594c9c49110805ef70f8)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**agents**) document Rust implementation guardrails - ([2b1c0a8](https://github.com/rsvalerio/ops/commit/2b1c0a81cda56fc77523b95064ca24aaed6ce85a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cli**) isolate user env, assert error messages, kill flaky sleep (TEST-11/15/18/25 TASKS-0953/0954/0955/0957) - ([31cfaf9](https://github.com/rsvalerio/ops/commit/31cfaf9aac309d69e5345b611baf7f45efe45bef)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) drop assertions for removed ToolStatus::Unknown variant - ([30bdeb3](https://github.com/rsvalerio/ops/commit/30bdeb34af136186f62dde284299eced0e0f9544)) - [@rsvalerio](https://github.com/rsvalerio)
- pin resolved-members amortisation via typed_manifest_cache (PERF-3 TASK-0969) - ([027c17d](https://github.com/rsvalerio/ops/commit/027c17dd3264356687c1fc887b574b334d6561f0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) extract shared manifest_cache from node/python (DUP-1 TASK-0973, TEST-18 TASK-0956) - ([9112219](https://github.com/rsvalerio/ops/commit/911221989c30f33151cc0237166ac3c1a42f4506)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) inline parse_package_metadata shims at call sites (DUP-3 TASK-0987) - ([6923215](https://github.com/rsvalerio/ops/commit/6923215aef9857402c34e025d8610ec74e24c80f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) share Debug-escape assertion via ops_about::test_support (DUP-3 TASK-0985) - ([0324c3e](https://github.com/rsvalerio/ops/commit/0324c3eaf71c27bfd8c7ea5ed05ea45873f11353)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) unify is_actionable predicates behind a relax_warning param (DUP-3 TASK-0989) - ([ad8648b](https://github.com/rsvalerio/ops/commit/ad8648b4ff9df6c2f5a5634cdaa8294eb811f084)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) collapse severity_icon/colorize_severity onto SeverityClass enum (DUP-3 TASK-0972) - ([0a97460](https://github.com/rsvalerio/ops/commit/0a9746060d7ff5dcb15e025c15bc8ade8690d682)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension/data**) collapse provider_names_iter into provider_names (API-3 TASK-0996) - ([eefdca8](https://github.com/rsvalerio/ops/commit/eefdca8b956518168a5a685ec5cdf4cd9b001ae0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**project_identity**) make stack_emoji defer to language_emoji canonical table (DUP-3 TASK-0983) - ([1bb9c51](https://github.com/rsvalerio/ops/commit/1bb9c514f30927ef074fece737c7f13eb75c8419)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) merge_alias_for routes through Entry API (PATTERN-1 TASK-0998) - ([1278620](https://github.com/rsvalerio/ops/commit/127862049c726668dccb07dfa0418f4c0f714e6a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) unify strip_ansi and visible_width behind one ANSI parser (DUP-1 TASK-0978) - ([f0f962b](https://github.com/rsvalerio/ops/commit/f0f962bb5e6c41f3e7a15c0fc4a88feb488fcf81)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) tokei_languages_view_sql returns String via TableName::from_static (ERR-5 TASK-1003) - ([42f1d64](https://github.com/rsvalerio/ops/commit/42f1d6486f166cdeb937e4a162e605359d509713)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) remove dead ToolStatus::Unknown variant (READ-7 TASK-0992) - ([f8462cb](https://github.com/rsvalerio/ops/commit/f8462cb0077ac6d27ac1a73d42e1e83c94afea1c)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close wave 69/71-75 tasks and TASK-0951 - ([5040f34](https://github.com/rsvalerio/ops/commit/5040f34521517b0826845ee5bec5f152ddbcffc3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) triage 22 findings into waves 69-75; close wave 70 - ([9c796d3](https://github.com/rsvalerio/ops/commit/9c796d33e1794caf40a86eb87da6cb2e5923466f)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.27.1](https://github.com/rsvalerio/ops/compare/0fbc6fa0c9ad080a7362f1242668d2bf705845a5..v0.27.1) - 2026-05-03
#### 🐛 Bug Fixes
- (**cli/theme**) use Debug for path/error logging to prevent log injection (ERR-7 TASK-0944) - ([aa3ae16](https://github.com/rsvalerio/ops/commit/aa3ae16da230ee481d02ea56b2a88d0b7aaf363f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/manifest**) add byte-cap for reads via read_capped_to_string and OPS_MANIFEST_MAX_BYTES (SEC-33 TASK-0932) - ([0fbc6fa](https://github.com/rsvalerio/ops/commit/0fbc6fa0c9ad080a7362f1242668d2bf705845a5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/stack**) use Debug for path/error logging and improve error handling (ERR-7 TASK-0945) - ([6c0a79c](https://github.com/rsvalerio/ops/commit/6c0a79c20c9a39db0218c7a3a7baa6a2aadb5654)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/subprocess**) add SpawnError struct to preserve label context in spawn failures (ERR-4 TASK-0925) - ([e651028](https://github.com/rsvalerio/ops/commit/e6510285f407f9b88fee79a50a080ac1ac4003eb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) use byte-capped manifest readers for config/schema files (SEC-33 TASK-0932) - ([be7daa8](https://github.com/rsvalerio/ops/commit/be7daa805633625ba681b91624c1ef14144bbaf7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/about**) use byte-capped manifest readers for workspace detection (SEC-33 TASK-0932) - ([30114ba](https://github.com/rsvalerio/ops/commit/30114bafbbd7dba2cb164fb629390bf4ff0e6055)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git/config**) reject dot-only path segments in remote URLs (SEC-13 TASK-0929) - ([7eda08d](https://github.com/rsvalerio/ops/commit/7eda08d952e0de86d2037fd85fcf4c7841d9fb0b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common/git**) use Debug for path/error logging to prevent log injection (ERR-7 TASK-0937) - ([69ff9f7](https://github.com/rsvalerio/ops/commit/69ff9f750602410e9631d794180c5ee731b3d282)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/tap**) use Debug for path/error logging to prevent log injection (ERR-7 TASK-0940) - ([612f0a7](https://github.com/rsvalerio/ops/commit/612f0a7649693a990408c77cfc349f676348d215)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/extensions**) use byte-capped manifest readers (SEC-33 TASK-0932) - ([f3badf5](https://github.com/rsvalerio/ops/commit/f3badf55d03f9a183cdd2c02ff8149634e7e2fee)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/plan**) byte-cap stdin reads at OPS_PLAN_JSON_MAX_BYTES (SEC-33 TASK-0924) - ([79e8b91](https://github.com/rsvalerio/ops/commit/79e8b91f5cd00752bcdf914ed1faee8d467a5ce3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme/sgr**) improve error handling in color formatting - ([ce1bc93](https://github.com/rsvalerio/ops/commit/ce1bc931265d35cdf2bcbcacc8494f5c1713f117)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**node/about**) add process-local cache for package.json to avoid duplicate reads (DUP-3 TASK-0931) - ([dccd975](https://github.com/rsvalerio/ops/commit/dccd9756c98dfb2eb7d981cea477000a31e6a702)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**deps**) update lockfile - ([a744f21](https://github.com/rsvalerio/ops/commit/a744f2123ef33f11ef4e0d1b94dc0eaf3bc487ec)) - [@rsvalerio](https://github.com/rsvalerio)
- add some more guidance to code agents - ([250f0f0](https://github.com/rsvalerio/ops/commit/250f0f02a0fcecb1075c9bbb437f508e06cc5b50)) - [@rsvalerio](https://github.com/rsvalerio)
- add code review tasks files - ([fe9bba3](https://github.com/rsvalerio/ops/commit/fe9bba3f70a2de4b490bf56439a9dcfd29912cec)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.27.0](https://github.com/rsvalerio/ops/compare/1181347cbdb14488ebf17e1e2573da7f8861f5ee..v0.27.0) - 2026-05-02
#### 🚀 Features
- (**core/project_identity**) add #[non_exhaustive] + new() to public sibling structs (TASK-0858) - ([5c111e2](https://github.com/rsvalerio/ops/commit/5c111e2a66f1e9d0b33e78c2e3458869a92591a2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/plan**) add run_plan_pipeline_to(&mut Write) for library reuse (TASK-0850) - ([bfd25ae](https://github.com/rsvalerio/ops/commit/bfd25ae7d5c17db759deafee3b8dacbe25aa99d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) add resolve_theme_owned no-clone variant via swap_remove (TASK-0836) - ([78bc0b8](https://github.com/rsvalerio/ops/commit/78bc0b8eedaf770e9b7bfb0f62032eb19cac6c75)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about**) cap manifest reads at 4 MiB (TASK-0831) - ([1181347](https://github.com/rsvalerio/ops/commit/1181347cbdb14488ebf17e1e2573da7f8861f5ee)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/about_card**) replace AboutCard::new with builder for non_exhaustive integrity (TASK-0892) - ([c1ea900](https://github.com/rsvalerio/ops/commit/c1ea900ab252a7c60f93aa5a9aacf54bdf41d8ed)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) preserve restrictive perms across atomic_write (TASK-0898) - ([6afd10d](https://github.com/rsvalerio/ops/commit/6afd10d43ec86867d54aaf28e10c9ed5273bb7ae)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) build atomic_write tmp basename from OsStr bytes (TASK-0837) - ([8c70061](https://github.com/rsvalerio/ops/commit/8c700616c371e55622b4e2fbc139cb121d752a60)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/expand**) preserve VarError cause via Error::source on ExpandError (TASK-0835) - ([91f720a](https://github.com/rsvalerio/ops/commit/91f720a778cf27b2cdb68d0721d7a145de3b9655)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/paths**) gate USERPROFILE fallback to non-Unix targets (TASK-0891) - ([3462d45](https://github.com/rsvalerio/ops/commit/3462d45dea988989e7f7e4c4f4b25b556d24391a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/subprocess**) propagate drain-thread panic as RunError::Io (TASK-0901) - ([9fc67e8](https://github.com/rsvalerio/ops/commit/9fc67e86c293fb33e2bbb21c1eb6749c0ae4c854)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) check cargo-upgrade exit status before parsing (TASK-0913) - ([161a701](https://github.com/rsvalerio/ops/commit/161a701b4351a79dcf788a5a4225e8f3700ef2bd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) TableName const-validated newtype for SidecarIngestorConfig.count_table (TASK-0856) - ([bd985dd](https://github.com/rsvalerio/ops/commit/bd985ddd84d2d49287a21a63cdf826ea28cc85aa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) widen data_sources.record_count to BIGINT (TASK-0885) - ([4331d44](https://github.com/rsvalerio/ops/commit/4331d444e08c57bef803085bc1034b2413eddbbd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb/ingest**) drop table inside ingest_mutex on refresh path (TASK-0909) - ([b45306d](https://github.com/rsvalerio/ops/commit/b45306d12273eb30f8e0b58c471fdf9197927255)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb/ingestor**) collect_sidecar JSON write via atomic_write (TASK-0911) - ([b52401b](https://github.com/rsvalerio/ops/commit/b52401bba015e7e1322b97b5c7062a140370ce3b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb/sql**) escalate DbError::MutexPoisoned/Timeout to error in query_or_warn (TASK-0855) - ([108805a](https://github.com/rsvalerio/ops/commit/108805affb34a8c359ff08fb6d72356148248239)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git/config**) byte-cap read_origin_url at 4 MiB (TASK-0910) - ([39669eb](https://github.com/rsvalerio/ops/commit/39669eb4a511e03a8ed9d00b709a51d38855f63c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git/config**) introduce RedactedUrl newtype to enforce userinfo invariant (TASK-0894) - ([c6628b6](https://github.com/rsvalerio/ops/commit/c6628b6f41798dcef3cdf4c62ccd3bb1df5f5f06)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hooks**) apply CwdEscapePolicy::Deny on hook-triggered exec path (TASK-0886) - ([df4e358](https://github.com/rsvalerio/ops/commit/df4e358ecdfca51d44b229ceb76a6ffd536ed410)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java/about**) decode XML entities in pom.xml extract_xml_value (TASK-0916) - ([5e0d8f7](https://github.com/rsvalerio/ops/commit/5e0d8f71c45b6847106f39bea99295bc9c40b77a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java/about**) strip XML comments in pom.xml line scanner (TASK-0846) - ([a7a34c4](https://github.com/rsvalerio/ops/commit/a7a34c470558e29a5f7ccc950a8f0f2d77e75775)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/build**) reject non-UTF-8 spec cwd loudly instead of lossy-expanding (TASK-0900) - ([3bbb94e](https://github.com/rsvalerio/ops/commit/3bbb94e36e8d7605e616f9bd2b734d899b1e8e12)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/results**) warn once on invalid OPS_OUTPUT_BYTE_CAP values (TASK-0840) - ([c110d12](https://github.com/rsvalerio/ops/commit/c110d1262cb5332fcc8cb2e62eeedf3a3484a9d8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/about**) recover typed_manifest_cache from poison with one-shot warn (TASK-0844) - ([5fe196d](https://github.com/rsvalerio/ops/commit/5fe196d0d3ddbf5370bd28b8a373ca13353a15f2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/about**) bound typed_manifest_cache and invalidate on mtime change (TASK-0843) - ([d60d07b](https://github.com/rsvalerio/ops/commit/d60d07bf54533e84b932b8d008a1a4332bf4cdb1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/cargo-toml**) map canonicalize NotFound to FindWorkspaceRootError::NotFound (TASK-0918) - ([69fc39e](https://github.com/rsvalerio/ops/commit/69fc39e207e280dbc8d850f2b5935fc0aaf276e9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/cargo-update**) strip_ansi iterates chars to preserve non-ASCII UTF-8 (TASK-0882) - ([0637b86](https://github.com/rsvalerio/ops/commit/0637b862c872b91cb81f50028f86b774c89b814a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/deps**) preserve missing cargo-deny severity as distinct sentinel (TASK-0845) - ([03fbd69](https://github.com/rsvalerio/ops/commit/03fbd69cb62b37e50ec5f37e2abb58b9a7c9790c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/tools**) cap cargo/rustup probe spawns with run_with_timeout (TASK-0914) - ([d80932a](https://github.com/rsvalerio/ops/commit/d80932a697b9586b62606ce12531477dfb4d161c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/about**) require required_version inside terraform block (TASK-0919) - ([87b703c](https://github.com/rsvalerio/ops/commit/87b703c42831a17913c3c351804347820b260cdc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/about**) require quoted required_version, strip comments, cap length (TASK-0853) - ([788a87a](https://github.com/rsvalerio/ops/commit/788a87a8c8ff882e27200dfba5299c509b9ed765)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/about**) sort read_dir fallback for deterministic required_version (TASK-0852) - ([4de1367](https://github.com/rsvalerio/ops/commit/4de136713cc03b270385e1fdef639bccc1abd119)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/about**) route .tf reads through manifest_io with warn-on-IO-error (TASK-0851) - ([240eeb1](https://github.com/rsvalerio/ops/commit/240eeb16d61f8c490348f91c8a42fe2a1e5dc8f0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/plan**) byte-cap read_json_file with OPS_PLAN_JSON_MAX_BYTES override (TASK-0915) - ([a8ff2ea](https://github.com/rsvalerio/ops/commit/a8ff2eabad39ee0e48aafa669f3eb2c14c7c52fb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/plan**) surface unrecognized actions as Action::Unknown (TASK-0833) - ([363e83b](https://github.com/rsvalerio/ops/commit/363e83b7ee229fb8c10cb383ca8b2785095a635c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/render**) skip terminal_size probe when is_tty=false (TASK-0849) - ([d216611](https://github.com/rsvalerio/ops/commit/d216611610fdc03406bab154e7062678a53243d4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) explicit f64 clamp in format_duration (TASK-0857) - ([fdcb8d9](https://github.com/rsvalerio/ops/commit/fdcb8d95e659cbd44c3ec8dbadcb3b883a482e9f)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**cli**) thread Arc<Config> end-to-end via CommandRunner::from_arc_config (TASK-0841) - ([60e00af](https://github.com/rsvalerio/ops/commit/60e00afb3f58b9a29e963bc3495e8b5441fd84d4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/extension**) hoist extension_summary out of per-row loop (TASK-0859) - ([619ded4](https://github.com/rsvalerio/ops/commit/619ded4672cc8c636ebce6a503aa24fa31e460d9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python/about**) cache pyproject.toml as Arc<str>, parse direct (TASK-0854) - ([aadb85b](https://github.com/rsvalerio/ops/commit/aadb85b3053cc62cfc2cf0d1ee0b4ec9691ad743)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/build**) switch canonical_workspace_cached to RwLock for read-mostly cache (TASK-0839) - ([e36406d](https://github.com/rsvalerio/ops/commit/e36406d5e4a80cdd5ab18db78ce99378693d96eb)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**cli/registry**) document + pin asymmetric collision policy (TASK-0904) - ([5e755ae](https://github.com/rsvalerio/ops/commit/5e755ae3053370b4026e76e25ab90201786ddd12)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) document atomic_write sync-only contract for async callers (TASK-0834) - ([15aa562](https://github.com/rsvalerio/ops/commit/15aa562388f4c88084ab81f2a8cce7eadb91c174)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/exec**) clarify emit_output_events alloc accounting + add Arc::ptr_eq regression (TASK-0838) - ([24e4e92](https://github.com/rsvalerio/ops/commit/24e4e9203192e49cfa759ae58cc9632fc2b7eb7c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli/registry**) split into discovery + registration submodules (TASK-0842) - ([5ee8fea](https://github.com/rsvalerio/ops/commit/5ee8fea3380b5a1c637a0f6385fe6c026dbcb540)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java/about**) split gradle.rs into lexer + parser submodules (TASK-0847) - ([e24e235](https://github.com/rsvalerio/ops/commit/e24e23586d49d6c728f1eeecfe3b2af2d786b508)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node/about**) split repo_url out of package_json (TASK-0848) - ([e29e7ba](https://github.com/rsvalerio/ops/commit/e29e7baefee5473b15e0d6e404af6a50a5b070dd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/plan**) mark public model types non_exhaustive (TASK-0832) - ([07b9af1](https://github.com/rsvalerio/ops/commit/07b9af11d3ef3b15a5cc62ce3e8f30e7e949afca)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.26.0](https://github.com/rsvalerio/ops/compare/d1b69bf537e8d05356d6afe272aea7fda8957162..v0.26.0) - 2026-05-02
#### 🚀 Features
- (**duckdb**) warn on ingest mutex poison recovery (TASK-0861) - ([bfda699](https://github.com/rsvalerio/ops/commit/bfda6991557f069c8935ebcc0931c89bd373b409)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) debug-log when remote URL fails parse (TASK-0863) - ([04cbef6](https://github.com/rsvalerio/ops/commit/04cbef670e99ddc9a1a8b90cbb8e016db95f00ce)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) env-overridable parallel and event-budget caps (TASK-0873) - ([bf19f8f](https://github.com/rsvalerio/ops/commit/bf19f8fd92260b007b6ca2c680498fc8daf0e7bf)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli/plan**) exhaustive display_cmd_for, child list for composites (TASK-0903) - ([8af7fbe](https://github.com/rsvalerio/ops/commit/8af7fbebec406da2f1e609ec8d0a44f382f8c9e4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/tools**) render ToolStatus via Display, not Debug (TASK-0896) - ([78b3f1a](https://github.com/rsvalerio/ops/commit/78b3f1acd5d42bed00e14e036ca8e5920b441cf3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) strip leading dot from atomic_write tmp basename (TASK-0908) - ([9aaef52](https://github.com/rsvalerio/ops/commit/9aaef5257308e3d037c75db13d4304ef435d83c6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) warn on atomic_write parent fsync failure (TASK-0899) - ([8c95763](https://github.com/rsvalerio/ops/commit/8c95763c9da11664b6e57bbde73f16ea102e3945)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) handle OsString in env var collection via vars_os() - ([5c13feb](https://github.com/rsvalerio/ops/commit/5c13feb235492df99aa1f5423c5c644d485f1dde)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/stack**) canonicalize start before parent walk (TASK-0902) - ([02c6706](https://github.com/rsvalerio/ops/commit/02c6706b571d63eee5697b8be1ca11ab519f7d34)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) preserve anyhow chain in external_err (TASK-0862) - ([b175792](https://github.com/rsvalerio/ops/commit/b175792818f202a64ff28fe44d762e19d96d39a4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) warn on non-NotFound IO errors reading HEAD (TASK-0887) - ([064d1c5](https://github.com/rsvalerio/ops/commit/064d1c50ac6218cf0efcd632b66b7edccec65bf5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) track peak traversal as usize directly (TASK-0889) - ([7729abd](https://github.com/rsvalerio/ops/commit/7729abddd738a786be50b4fb5d5d400929e37e90)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python/about**) recover from pyproject cache mutex poison (TASK-0878) - ([4cdb08c](https://github.com/rsvalerio/ops/commit/4cdb08c0742ca1291edf915e85e1924a590d47e5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python/about**) bound pyproject cache residency (TASK-0867) - ([fbf6184](https://github.com/rsvalerio/ops/commit/fbf61841ebd607ec6feb241eecd54053cf5fc5b2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) typed io error on missing stdio pipes (TASK-0906) - ([79a2124](https://github.com/rsvalerio/ops/commit/79a212415ebb59c118118cb84311a07f5655e57a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/plan**) route cleanup failures through tracing::warn (TASK-0921) - ([8cbd916](https://github.com/rsvalerio/ops/commit/8cbd916a385a4b40d25530f0f1ffd0ebb8eb9e3c)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**cli**) use current_thread tokio runtime for sequential plans (TASK-0875) - ([370db24](https://github.com/rsvalerio/ops/commit/370db24817ee550a44aee1afe8edf2b65b887121)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps/format**) drop intermediate AdvisoryRow Vec (TASK-0880) - ([c514fa7](https://github.com/rsvalerio/ops/commit/c514fa73a30173de3e9c6ea51cb868bf8ac94e8b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) zero-clone Context cwd via from_cwd_arc (TASK-0890) - ([af951b1](https://github.com/rsvalerio/ops/commit/af951b19e6269efe2054e39fcc91b4e88b1d0312)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension/data**) add provider_names_iter to skip Vec alloc (TASK-0877) - ([2bc4910](https://github.com/rsvalerio/ops/commit/2bc4910a2c55f240570ade94d5534801abf69564)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) O(1) package_by_name/id via lazy index (TASK-0883) - ([cd71d81](https://github.com/rsvalerio/ops/commit/cd71d81ccdc38160c9c7979465ca52ebfb569041)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/about**) inline cwd lossy borrow on coverage hot path (TASK-0917) - ([4c37413](https://github.com/rsvalerio/ops/commit/4c374137c6a6931bf22707d145e30c88a60ad5c4)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**duckdb**) clarify LoadResult API surface, drop dead_code (TASK-0879) - ([15f7aac](https://github.com/rsvalerio/ops/commit/15f7aac4689a097502cc658b293b4c03720a3f2a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) document CommandRegistry Deref as intentional surface (TASK-0874) - ([d08a874](https://github.com/rsvalerio/ops/commit/d08a874b3b574ca05983832718bd2fa37c4ac9f2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) document ProgressDisplay !Send marker, add static check (TASK-0907) - ([a8e66e8](https://github.com/rsvalerio/ops/commit/a8e66e8baaf5535881b61aace167f99eb3b2e786)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) warn on excessive in-flight capture budget (TASK-0905) - ([6d5236b](https://github.com/rsvalerio/ops/commit/6d5236b63ecf261d2d7317d8eb76aef7605eeb92)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**run-before-commit**) assert clamp warn emission (TASK-0897) - ([442a8e5](https://github.com/rsvalerio/ops/commit/442a8e53db8a5ba9ba9a6b436dac92c5f2c874f6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/display**) enhance render configuration tests - ([26f2999](https://github.com/rsvalerio/ops/commit/26f29993ee99a7ca4706a0eacfa0e01debc452a2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) update rendering tests for improved configuration - ([f7f796c](https://github.com/rsvalerio/ops/commit/f7f796c819cb206ef224d6ffc464f20903089654)) - [@rsvalerio](https://github.com/rsvalerio)
- fix display map expectation and working directory assertion - ([c6cc3c7](https://github.com/rsvalerio/ops/commit/c6cc3c7f547751c30b1fa197e1b513930996f8f7)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) use Config::empty() instead of Config::default() - ([55a80f9](https://github.com/rsvalerio/ops/commit/55a80f9e2c653d4f5a02e7099972515c5d19bb2e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) drop misleading from_ref wrapper (TASK-0895) - ([e620fb5](https://github.com/rsvalerio/ops/commit/e620fb5a118784fbbdc7ed80f83f388d9c189b2a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) typed FindWorkspaceRootError variants (TASK-0871) - ([e287b82](https://github.com/rsvalerio/ops/commit/e287b8230301aa64e8d32981a756fc2d3b59ee66)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-update**) derive Copy on UpdateAction, drop clones (TASK-0870) - ([fc2a6a8](https://github.com/rsvalerio/ops/commit/fc2a6a8c70338738db84134106b64c6cb676905e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) group plan args into PlanShape struct (TASK-0866) - ([5003f86](https://github.com/rsvalerio/ops/commit/5003f865d0e3a3c98a6c3aaef504f3419969b0c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) improve extension and command execution interfaces - ([b541f9b](https://github.com/rsvalerio/ops/commit/b541f9ba203b3004930a8ddaa7cb063a72f22470)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/registry**) unify Owner enum across command and data paths (TASK-0876) - ([d901f88](https://github.com/rsvalerio/ops/commit/d901f8889745de79f71dfcf9f01a8cc214b811f2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/tools**) improve tools command rendering and configuration - ([c27f543](https://github.com/rsvalerio/ops/commit/c27f5432934bbf107c353a0251b79604b798d8d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) improve loader and tool configuration handling - ([0555cf7](https://github.com/rsvalerio/ops/commit/0555cf74e5042c8d824daae2c0c90ec6b1ff58d4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) improve expansion and library exports - ([3f8e762](https://github.com/rsvalerio/ops/commit/3f8e762dd921bd034997678f39e47ff95579be83)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) gate Config Default to test, add empty() (TASK-0872) - ([40c0940](https://github.com/rsvalerio/ops/commit/40c0940766e19f375a1751ed64b31d852605e7c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/paths**) improve path handling and resolution - ([c6ac0f2](https://github.com/rsvalerio/ops/commit/c6ac0f2f68fb972953bae7fb1b1fa62d9ffd5b12)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) newtype SourceName/WorkspaceRoot for swap safety (TASK-0912) - ([01ffe3d](https://github.com/rsvalerio/ops/commit/01ffe3d90b37582f7780f82ddd5292f828301aa5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/about**) improve data providers and card generation - ([ce53e78](https://github.com/rsvalerio/ops/commit/ce53e7837fab1bd16c612a00f69954bae1deec53)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/git**) improve provider implementation - ([812dcfc](https://github.com/rsvalerio/ops/commit/812dcfc89dd861d5f669c0ee60244643319a17d2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/run-before-commit**) improve hook configuration and execution - ([ee60d69](https://github.com/rsvalerio/ops/commit/ee60d6914d5d28e8a893046fd2abbe7d2c765989)) - [@rsvalerio](https://github.com/rsvalerio)
- (**maven**) unify project opener classifier (TASK-0923) - ([7b0a5ac](https://github.com/rsvalerio/ops/commit/7b0a5ac4ced280e1fb689fc3f679c8bb8ce0ab8c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**maven**) extract try_set_once helper for first-write-wins (TASK-0869) - ([aa0a8da](https://github.com/rsvalerio/ops/commit/aa0a8dab38ff250f6b8d4325734c4ab51a07c06e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**project_identity**) improve card generation and display - ([4c2c91e](https://github.com/rsvalerio/ops/commit/4c2c91e59192b105d8524d01dd883b10384e4e5b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-before-commit**) name STDERR_DRAIN_GRACE const (TASK-0864) - ([f667da1](https://github.com/rsvalerio/ops/commit/f667da165cbaa524d58b772b427188748c298830)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/command**) improve execution and concurrency handling - ([7b68737](https://github.com/rsvalerio/ops/commit/7b687375ef4fefeb4192e903a5fe652814a94cc8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/display**) improve render configuration and output handling - ([99e0566](https://github.com/rsvalerio/ops/commit/99e0566410e7be452f19bdeba3ad3d585c76429a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform**) drop dead "." sentinel from version scan (TASK-0868) - ([6ee2a85](https://github.com/rsvalerio/ops/commit/6ee2a85c0cc250d47e3914bd6de1dea93133be37)) - [@rsvalerio](https://github.com/rsvalerio)
- (**terraform/plan**) name table-width magic numbers (TASK-0920) - ([abd38ed](https://github.com/rsvalerio/ops/commit/abd38ed3ec8b75e4e3bc740b54f9ab665850e100)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) apply_with_prefix takes Option<&str> (TASK-0893) - ([8551a0d](https://github.com/rsvalerio/ops/commit/8551a0d26bc3be599e547dbb1770023194b6b743)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) fold StepLineTheme trait into ConfigurableTheme (TASK-0865) - ([4b68b21](https://github.com/rsvalerio/ops/commit/4b68b216682318c6a1af46dfeba6864a61cd36ec)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) improve configuration, resolution, and styling logic - ([76fddd2](https://github.com/rsvalerio/ops/commit/76fddd2e7eca07a4018e243c66c05c619e12ba8b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme/style**) split into sgr and strip submodules (TASK-0881) - ([06ed6f4](https://github.com/rsvalerio/ops/commit/06ed6f496e3edfa03ca72b278549e5dda67eab2e)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) update code review wave 69 findings and task statuses - ([472eacd](https://github.com/rsvalerio/ops/commit/472eacd80aa0f08fa9211e132ca5ba42bb96943f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) add #[non_exhaustive] to extension structs (TASK-0922) - ([363b071](https://github.com/rsvalerio/ops/commit/363b07113d1d318ea8d8c0b8f0d338c41a410339)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) add #[non_exhaustive] to public wrappers (TASK-0884) - ([a0f4ba0](https://github.com/rsvalerio/ops/commit/a0f4ba0081a57b8d11338521c12f0e99157a0143)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei**) demote TOKEI_DEFAULT_EXCLUDED to pub(crate) (TASK-0888) - ([046771f](https://github.com/rsvalerio/ops/commit/046771ffc39a1cd7dfde91dd6b1ebd15377503bf)) - [@rsvalerio](https://github.com/rsvalerio)
- add #[non_exhaustive] to PomData and PackageJson (TASK-0860) - ([b5acdd1](https://github.com/rsvalerio/ops/commit/b5acdd15eb2ffd4aba2d18e27b0be0a485372e9b)) - [@rsvalerio](https://github.com/rsvalerio)
- change before push command to `qa` sub command - ([d1b69bf](https://github.com/rsvalerio/ops/commit/d1b69bf537e8d05356d6afe272aea7fda8957162)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.25.0](https://github.com/rsvalerio/ops/compare/cc7d4330ec8762ac772654237cc26a60f72c1aa2..v0.25.0) - 2026-05-01
#### 🚀 Features
- (**cli**) add terraform plans subcommand with options - ([47ade9a](https://github.com/rsvalerio/ops/commit/47ade9ab99ea8165b89681d11be5f793b938e6ad)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-terraform**) add terraform plan and about extensions - ([1ef2e5b](https://github.com/rsvalerio/ops/commit/1ef2e5beb85fb765cbafc1655e3c5ce86699fb21)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**test**) stabilize flaky tracing capture and timeout tests under parallel execution - ([3ff8c64](https://github.com/rsvalerio/ops/commit/3ff8c64296c3d20ca086511bf045fee855c8abee)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**deps**) update dependencies - ([cc7d433](https://github.com/rsvalerio/ops/commit/cc7d4330ec8762ac772654237cc26a60f72c1aa2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**core**) improve terraform detection using file extensions - ([f1a1eac](https://github.com/rsvalerio/ops/commit/f1a1eacc12fcc00a72743be13b0c13f4bc0bd46b)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**config**) simplify ops toml configuration - ([ab69e89](https://github.com/rsvalerio/ops/commit/ab69e89a8b93dd5cc2c22db9627274862410813a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.24.0](https://github.com/rsvalerio/ops/compare/9db5022b6558b73609a38ff0b6ed9ea5ae832ed6..v0.24.0) - 2026-05-01
#### 🚀 Features
- (**extensions-python/about**) add manifest caching layer - ([b399ec1](https://github.com/rsvalerio/ops/commit/b399ec1d2812358bf1fb2f592a20361f62a391bd)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**extensions-rust**) tighten tool probe matching and dependency introspection - ([90f3009](https://github.com/rsvalerio/ops/commit/90f30096e08d127af85d957d470bdc60adf17f8f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/cargo-toml**) improve inheritance resolution logic - ([dd06355](https://github.com/rsvalerio/ops/commit/dd063558fe0dd6d0cdfacb869b4875ac57fca7a6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/duckdb**) tighten SQL validation and ingest paths - ([083aa0a](https://github.com/rsvalerio/ops/commit/083aa0a4b28d5e7dbbd02e28cfb60651de31d1c6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/git**) harden git config and remote URL parsing - ([20a1b5b](https://github.com/rsvalerio/ops/commit/20a1b5b11a1e2b065496509813468bd8f8de7512)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/hooks**) add install validation and normalize dispatch patterns - ([08710df](https://github.com/rsvalerio/ops/commit/08710df1d2290fd194c4f6117fe0b9d020a81919)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- add comphreensive doc mapping commsnds and aliases - ([eff9d96](https://github.com/rsvalerio/ops/commit/eff9d960a05b804066965ac6992a33fa46f55405)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cli/run_cmd**) add command execution tests - ([e793490](https://github.com/rsvalerio/ops/commit/e793490e534e710dcc9b8ea082c0fd6d879bdec7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/duckdb**) add counting fixture for in-memory ingest - ([1b5e015](https://github.com/rsvalerio/ops/commit/1b5e0155e7c8ca0b9bf76c4abb3ec9cddaf71d6a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/command**) add expand error handling tests - ([db2960b](https://github.com/rsvalerio/ops/commit/db2960b1bd0cd3aaaf059fb6fba8d5aab44c5c71)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**deps**) update dependencies - ([9d13fcb](https://github.com/rsvalerio/ops/commit/9d13fcbb8c1710d2a0ea015d91d762f3dd408d8b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ops**) split test command to run ignored tests separately - ([c7a30f7](https://github.com/rsvalerio/ops/commit/c7a30f7a26e1cf9d840408449635177741954160)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) improve extension registry and help rendering - ([efb6c20](https://github.com/rsvalerio/ops/commit/efb6c20bbec266334437bd4ab1184375f1c800a3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) improve extension registry, command dispatch and help rendering - ([27b6d77](https://github.com/rsvalerio/ops/commit/27b6d7763c271c337166060eef3f442732791809)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/run_cmd**) improve command execution and planning - ([6a5f512](https://github.com/rsvalerio/ops/commit/6a5f512b60d10562662283c0c684d6813b502acd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) harden subprocess invocation and error propagation - ([35873e8](https://github.com/rsvalerio/ops/commit/35873e86ff50ee59b72412f7dd1c2235cafb2000)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) harden config loading, merging, expansion and subprocess handling - ([0d818cb](https://github.com/rsvalerio/ops/commit/0d818cbd9509f3ee35d90073bef54e70eaf66589)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) improve inheritance resolution and merge logic - ([15c4b4e](https://github.com/rsvalerio/ops/commit/15c4b4eb71de7dd907a1d654f706ebabe91b0052)) - [@rsvalerio](https://github.com/rsvalerio)
- (**display**) improve output formatting, error styling, and progress rendering - ([ed90dc1](https://github.com/rsvalerio/ops/commit/ed90dc1ef2aec689558b0d1701c1f73165486729)) - [@rsvalerio](https://github.com/rsvalerio)
- (**display**) improve output formatting and progress state tracking - ([0e935f9](https://github.com/rsvalerio/ops/commit/0e935f9bab0cb1a2cc8466f1940fe85d08bb1cc6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**display**) improve output formatting and progress state handling - ([c7b04a9](https://github.com/rsvalerio/ops/commit/c7b04a9f37d8c0ac46602585da4deae85cd7c87f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) improve extension interface and testing - ([7e5f61f](https://github.com/rsvalerio/ops/commit/7e5f61fc6151425a936c80bfe828fae6781d69f7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension/data**) add duplicate detection for data providers - ([6002b20](https://github.com/rsvalerio/ops/commit/6002b20012b34ad401e6a45c22d6c000095abf21)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) improve data handling, testing, and SQL generation - ([1451f5e](https://github.com/rsvalerio/ops/commit/1451f5e5083b5719cfda741dc6f1decdb2d6968c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/about**) improve unit and coverage data providers - ([50892dd](https://github.com/rsvalerio/ops/commit/50892dd01957125a9ed746396b3654cc68c574e3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/deps**) restructure parsing and formatting logic - ([a8c5bd0](https://github.com/rsvalerio/ops/commit/a8c5bd094825b94547ae57dbfa0cbe986253b905)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/test-coverage**) generalize coverage field reading and add record count test - ([9bbe665](https://github.com/rsvalerio/ops/commit/9bbe6654ee5513703f7ea49db68d204031b20d82)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/tools**) tighten install spawn and probe matching - ([1836ba8](https://github.com/rsvalerio/ops/commit/1836ba83bb33a3a0461b87554c99cffc41264206)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/about**) consolidate text utilities and card rendering - ([567b521](https://github.com/rsvalerio/ops/commit/567b521d57d9103502352b7c3e7f71c46b2fd001)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/duckdb**) harden SQL generation and concurrent ingest handling - ([4c9f6b2](https://github.com/rsvalerio/ops/commit/4c9f6b2e800c3a835d3f9f6da33313da720c4a56)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/hooks**) validate install and normalize dispatch patterns - ([df03f1a](https://github.com/rsvalerio/ops/commit/df03f1a8fa4e256deaa7933c7be80109185c8dcf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/manifest**) improve parsing and normalization across languages - ([120546d](https://github.com/rsvalerio/ops/commit/120546d4f30b460a0cfc501eedf50729cbbca5d3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) restructure command execution, orchestration, and results handling - ([a8404c4](https://github.com/rsvalerio/ops/commit/a8404c4f64f86af7d0f8b12e49f2073079e3d591)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/command**) deduplicate UnknownCommand error type - ([fa5a79d](https://github.com/rsvalerio/ops/commit/fa5a79d9a6f814e0d4c10d6b158543e3ba1e853b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/command**) enhance execution, resolution, and event emission - ([d41f127](https://github.com/rsvalerio/ops/commit/d41f12728efc97bba16d4c42f081bc45a70aa4c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) improve configuration exposure and step line rendering - ([2814dca](https://github.com/rsvalerio/ops/commit/2814dcacc3f13d934ab63c6c185cb9e64cc4fd73)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) update code review wave 64 task statuses - ([9a1f761](https://github.com/rsvalerio/ops/commit/9a1f7619359759558eccf3bc16c47e393886c32a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) update task descriptions and categorization - ([76f2adf](https://github.com/rsvalerio/ops/commit/76f2adf9b997d0134b7f55cd783fcb3c6404a828)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) add code review waves 60-68 and track ops-duckdb regression - ([168316f](https://github.com/rsvalerio/ops/commit/168316fcf2345ce0315a66989d6533177bb3233f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) refresh issue tracking and update task status - ([3d444c4](https://github.com/rsvalerio/ops/commit/3d444c419028a9361997f75a84ae2049932c8e98)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) refresh wave open tasks - ([924a7b3](https://github.com/rsvalerio/ops/commit/924a7b3586c62a18c8e2a4cac4956db69580164d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) refresh code-review plan waves 55-59 - ([5646b21](https://github.com/rsvalerio/ops/commit/5646b21bb3fd63ba7b9e9e2b44f114fbbdb6fc43)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) archive waves 11-19 completed items - ([9db5022](https://github.com/rsvalerio/ops/commit/9db5022b6558b73609a38ff0b6ed9ea5ae832ed6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ci**) skip broken ops deps command for a moment - ([bc8d843](https://github.com/rsvalerio/ops/commit/bc8d843a92e82c88784dc9ecc021197741921db1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) update Cargo.lock - ([a23231b](https://github.com/rsvalerio/ops/commit/a23231be77c4035593bbb7aadce73bc5a766e4ac)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump Cargo.lock - ([ce6a35b](https://github.com/rsvalerio/ops/commit/ce6a35bd3248f639e6fdaa44571a2f2467f8f1a1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump Cargo.lock - ([2499438](https://github.com/rsvalerio/ops/commit/2499438a831a32fa9d7f88d2103366f202735e10)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) tighten deny.toml constraints - ([c8497be](https://github.com/rsvalerio/ops/commit/c8497be6ad362b4615b38e4bddf2dadcf5761c6e)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.23.1](https://github.com/rsvalerio/ops/compare/ce8b4bf69cc3f1809d77b15e358b93d1756eba2c..v0.23.1) - 2026-04-30
#### 🐛 Bug Fixes
- (**cli**) document parse_log_level write swallow and cover failing-writer fallback - ([513320c](https://github.com/rsvalerio/ops/commit/513320cc8b7df53785bbeb7926e5ec5fbb504181)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) log overlay key collisions and conf.d read errors - ([4c6ccc4](https://github.com/rsvalerio/ops/commit/4c6ccc4fad9963102ebecce51288c2845f066761)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/stack**) warn and return empty commands instead of panicking on bad default TOML - ([cdd5c18](https://github.com/rsvalerio/ops/commit/cdd5c1838ae0dc42c591bf7b52e731e245e633b7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/subprocess**) log pipe-drain truncations instead of silently dropping output - ([3ce0941](https://github.com/rsvalerio/ops/commit/3ce0941c0ce1472e55137ee4aa8ef3028be4dbd0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/text**) log non-NotFound IO errors in for_each_trimmed_line - ([64a5748](https://github.com/rsvalerio/ops/commit/64a57482c5b82953758cd33df12c594e474d855a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-go/about**) handle replace directives and harden module parsing - ([e1d4ae9](https://github.com/rsvalerio/ops/commit/e1d4ae9ab9493d596f943dd211f394f66ac8b1f8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-java/about**) tighten gradle/pom parsing edge cases - ([f48ac86](https://github.com/rsvalerio/ops/commit/f48ac865893b6f46d487ae98cceef6d7b1a1dbb5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-node/about**) harden package.json fields and unit detection - ([2b3d105](https://github.com/rsvalerio/ops/commit/2b3d1050c8525a13f4ff8c0c8309c175def1287c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-python/about**) harden pyproject parsing and unit detection - ([8184544](https://github.com/rsvalerio/ops/commit/8184544e14bfd2ad3bf90e6fc88bff9cd84c898d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/cargo-toml**) extend inheritance coverage and types - ([cc7e7e6](https://github.com/rsvalerio/ops/commit/cc7e7e624024e3bb71bfa18bc54a5403634e4e46)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/cargo-update**) tighten cargo-update output handling - ([d6c6dbc](https://github.com/rsvalerio/ops/commit/d6c6dbc094612324be1f54c8a41c29c93611c419)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/deps**) expand severity and diagnostic coverage - ([e9ba2e6](https://github.com/rsvalerio/ops/commit/e9ba2e63e5bf9ab64499140a387f1c83ef48042f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/metadata**) harden ingest invariants - ([dcd9ff4](https://github.com/rsvalerio/ops/commit/dcd9ff4c9c87446f68460dc114f97ad20d614f11)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/test-coverage**) tighten ingestor and trim redundant lib code - ([b756ffc](https://github.com/rsvalerio/ops/commit/b756ffcc1ca440a0fedbb2295cfffdf1a5212d65)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/tools**) tighten install spawn and probe matching - ([4747b64](https://github.com/rsvalerio/ops/commit/4747b64cba95e831ac2ee8f99fc5e61b1d23b25d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/about**) tighten manifest_io errors, coverage helpers and workspace logging - ([54b86b0](https://github.com/rsvalerio/ops/commit/54b86b04d1fd172d9e7fae0ff0eecd70749df735)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/duckdb**) tighten error mapping and SQL ingest paths - ([0096e12](https://github.com/rsvalerio/ops/commit/0096e12558a1c66004d68d20e3fe7392cef2bc1a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/git**) honour git config last-wins and harden remote URL parsing - ([fd0d09b](https://github.com/rsvalerio/ops/commit/fd0d09b4bfda4c6bb60afafd0e69f1ff6a4b2156)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/run-before-commit**) bound subprocess wait with wait-timeout and tracing - ([9352fdb](https://github.com/rsvalerio/ops/commit/9352fdb5f795abe6505bd2ae1c64c191543a9a32)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/tokei**) harden ingestor and trim redundant tests - ([4153844](https://github.com/rsvalerio/ops/commit/415384494ed9a4ec534a5179da13d606f5bdb29d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/command**) warn on alias collisions across command stores - ([fab8944](https://github.com/rsvalerio/ops/commit/fab8944e4748e06e46219f9da8232d49631e33eb)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**workspace**) promote wait-timeout and pull tracing into hook extensions - ([ce8b4bf](https://github.com/rsvalerio/ops/commit/ce8b4bf69cc3f1809d77b15e358b93d1756eba2c)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) refresh triage queue, add terraform plan doc, drop completed plan - ([19c6721](https://github.com/rsvalerio/ops/commit/19c6721ea3c3e6e16c4559928a46a73461ee2179)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.23.0](https://github.com/rsvalerio/ops/compare/1ded6161057eb63d72355ea530006b35ff6ba8e6..v0.23.0) - 2026-04-29
#### 🚀 Features
- (**cli**) preserve cwd bytes in dry-run and tighten registry/tools wiring - ([d83d555](https://github.com/rsvalerio/ops/commit/d83d555559c0b9d874db76b60c50d9b188649400)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) warn on unknown stacks and validate composite config refs - ([a1007b5](https://github.com/rsvalerio/ops/commit/a1007b543d0df9a57f522d4ed9d59afae599e271)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) detect intra-extension command collisions and apply non_exhaustive - ([9f68395](https://github.com/rsvalerio/ops/commit/9f68395889f341cbf55ce7efeb4f677350caefd1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/about**) extract manifest_io and tighten card/text rendering - ([20ee6ac](https://github.com/rsvalerio/ops/commit/20ee6ac34e65f89e6eba4c1eb85d93f48b231b66)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**extensions-go/about**) handle go.work use blocks and harden module parsing - ([498814d](https://github.com/rsvalerio/ops/commit/498814dd39fe590016ad439764fadad1540fe4e0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-java/about**) tighten gradle/pom parsing and align IO error handling - ([7a0cbd8](https://github.com/rsvalerio/ops/commit/7a0cbd8de1e26e417757cdd2c1931eae2ae4e9a5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-node/about**) trim metadata fields and detect packageManager edge cases - ([a9c63f0](https://github.com/rsvalerio/ops/commit/a9c63f0a005dcd439f8cd0787600c45a1de154bb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/about**) align identity/coverage provider with query_or_warn convention - ([d258203](https://github.com/rsvalerio/ops/commit/d25820374f59f35143cfede475e075985c3b4666)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/cargo-toml**) respect kebab-case default-features and harden inheritance - ([cf1edc0](https://github.com/rsvalerio/ops/commit/cf1edc0f8515cdc2ae6f62cda7dc900fd188ff98)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/deps**) handle missing severities and unknown deny diagnostic codes - ([a5692ce](https://github.com/rsvalerio/ops/commit/a5692ce2d16c2cb8c131b3f03d47c4b647b48c5a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/metadata**) enforce single-row invariant and surface load errors - ([bb3d4c0](https://github.com/rsvalerio/ops/commit/bb3d4c086c866bd3c627be1e4ffdfaeab87fcdd2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/test-coverage**) retain all coverage entries and validate section types - ([22f653b](https://github.com/rsvalerio/ops/commit/22f653be2ff4a47c082a9ab338d8139a73e7040b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/tools**) tighten rustup component matching and apply non_exhaustive - ([8d18dc4](https://github.com/rsvalerio/ops/commit/8d18dc45dcb74d9feef0c8e96b6e084489310d30)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/duckdb**) apply quoted_ident wrapper and apply non_exhaustive to public types - ([0da859c](https://github.com/rsvalerio/ops/commit/0da859cf6000051aab059223d37e74bc374ce767)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/git**) honour git config last-wins semantics for origin URL - ([aefc135](https://github.com/rsvalerio/ops/commit/aefc135953234e03b401aecea1410f83b780a425)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/hooks**) fsync new hooks and bound staged-file git wait - ([1406eb5](https://github.com/rsvalerio/ops/commit/1406eb50fbd75f074c0f95be15af29c30370b833)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/tokei**) preserve LanguageStat percentages and quote view identifiers - ([2b1667b](https://github.com/rsvalerio/ops/commit/2b1667be7ff376a0afc6c5be7af521c3adbf55ad)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**core**) memoize OPS_OUTPUT_BYTE_CAP and mark subprocess errors non_exhaustive - ([4f3c163](https://github.com/rsvalerio/ops/commit/4f3c163ff5b1c0b2d92cf8dd54140889171bf564)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-python/about**) avoid full tool.uv deserialization and align unit detection - ([cc80abb](https://github.com/rsvalerio/ops/commit/cc80abbd8f293fbe2919102c6237a31e2c042936)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**extensions-rust/cargo-update**) reuse format_error_tail and apply non_exhaustive - ([2fa2437](https://github.com/rsvalerio/ops/commit/2fa24378f35614ba325d390a05f762fc72e5baef)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) introduce abort module and bound parallel exec watchdog - ([7e51ce2](https://github.com/rsvalerio/ops/commit/7e51ce291fd2828ed9b56ea87e5ee7c051a140ad)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) split display into finalize/tap modules and bound stderr ring - ([b034536](https://github.com/rsvalerio/ops/commit/b034536b2493971ba4e8c8cedc1f2546dd404c00)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) standardize toml, proptest, serial_test to workspace refs - ([27307be](https://github.com/rsvalerio/ops/commit/27307be8a10dfddd5306cb5d4bfcf2837ad03219)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close wave 38 and 41-50 code-review tasks - ([7917aa4](https://github.com/rsvalerio/ops/commit/7917aa49006bb59f76410d4e650402db3ad3774d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) add wave 41-50 plans and new triage tasks - ([1ded616](https://github.com/rsvalerio/ops/commit/1ded6161057eb63d72355ea530006b35ff6ba8e6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) refresh workspace dependencies and lockfile - ([1fe1155](https://github.com/rsvalerio/ops/commit/1fe1155a2d36e6ba4f84e3c51c60d75dbf0deb6c)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.22.0](https://github.com/rsvalerio/ops/compare/a5cd81aabc4a6cb2bdc9985dc4d32eb0430f99c2..v0.22.0) - 2026-04-29
#### 🚀 Features
- (**core**) enhance configuration loading and identity metrics - ([d95dc73](https://github.com/rsvalerio/ops/commit/d95dc731daf91c31251b89b5ee0533d439a3a7f2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cargo-toml**) prefer workspace root over member manifest and apply non_exhaustive - ([df6d02d](https://github.com/rsvalerio/ops/commit/df6d02d7f407dff804df29f6ef6b50e98f450073)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-update**) validate exit status and optimize parse hot path - ([8f21533](https://github.com/rsvalerio/ops/commit/8f21533df77829f0759b39bca97edcbeebea7066)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) handle unknown diagnostic codes and optimize deny output parsing - ([2f73be8](https://github.com/rsvalerio/ops/commit/2f73be80889ec15c5544acc1cf9b9f1b1ffe2aa5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/about**) surface manifest load errors and drop false-positive metrics - ([97354b2](https://github.com/rsvalerio/ops/commit/97354b281fb0144564b809bf974f075402b8ecdb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) validate component and toolchain args in install_rustup_component_with_timeout - ([eca7bf2](https://github.com/rsvalerio/ops/commit/eca7bf269344e3280ed8b863d1d1ec749e8601b6)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**metadata**) cache member id sets and surface ingestor cleanup errors - ([d37e0af](https://github.com/rsvalerio/ops/commit/d37e0afac64e747a98b59c31e03dd1bf91e137a8)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**cargo-toml**) split 1363-line tests into per-area submodules - ([ff9c921](https://github.com/rsvalerio/ops/commit/ff9c921cfb614c3a459a02f5d24284826175b73c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) consolidate command handlers and error paths - ([e8d5569](https://github.com/rsvalerio/ops/commit/e8d55696496f4f4bea448c56075593fac9fe1c81)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/about**) improve unit enrichment and coverage - ([9518e97](https://github.com/rsvalerio/ops/commit/9518e974d49d2de58b47acf0ac12ecd88d4f84d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/about**) consolidate providers into shared module - ([2ca6749](https://github.com/rsvalerio/ops/commit/2ca6749ea4fe1ac14e36fc7c1757db54258dc6b9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/duckdb**) add connection safety and query validation - ([488dbe7](https://github.com/rsvalerio/ops/commit/488dbe7b6f3381cb44cadef394697871eecbdf80)) - [@rsvalerio](https://github.com/rsvalerio)
- (**language-extensions**) improve metadata parsing and analysis - ([f927352](https://github.com/rsvalerio/ops/commit/f927352122b8c61d0ed21f5278d5f95b7ffdc9fb)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add task definitions for code-review wave 40 - ([8de011b](https://github.com/rsvalerio/ops/commit/8de011b28127295d46585ee889b630d973ac9936)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 36 code-review tasks - ([9daac35](https://github.com/rsvalerio/ops/commit/9daac351533c260d472d4f33960da82469055f16)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 35 code-review tasks - ([a5cd81a](https://github.com/rsvalerio/ops/commit/a5cd81aabc4a6cb2bdc9985dc4d32eb0430f99c2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) update lock file - ([bca0ed4](https://github.com/rsvalerio/ops/commit/bca0ed4e333610bda542a21d73d3315eb6a5a95e)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.21.1](https://github.com/rsvalerio/ops/compare/b7ac48aac3b39aafd54156c48201302f6781feab..v0.21.1) - 2026-04-28
#### 🐛 Bug Fixes
- (**core/expand**) surface shellexpand errors and drop false-positive diamond cycle - ([b7ac48a](https://github.com/rsvalerio/ops/commit/b7ac48aac3b39aafd54156c48201302f6781feab)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/resolve**) reject absolute spec_cwd escape under Deny policy - ([b08b9ca](https://github.com/rsvalerio/ops/commit/b08b9cad82a1f9cfe71420787be6e98c0761f6d8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/results**) keep tap log handle across transient I/O errors and respect output cap - ([2b4dc8c](https://github.com/rsvalerio/ops/commit/2b4dc8c8d0861c019bf3d5cf3d8bac1d9f3f19c9)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**core/output**) cap CommandOutput stdout/stderr at a per-stream byte limit - ([53465bf](https://github.com/rsvalerio/ops/commit/53465bf05749bd26008dc0e5ffc487bbd5541e03)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/subprocess**) use wait-timeout instead of 100ms thread::sleep poll - ([9461f79](https://github.com/rsvalerio/ops/commit/9461f79ea88711f771a53e9957411160c9329181)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**runner/command**) split 1705-line tests.rs into per-area submodules - ([af29547](https://github.com/rsvalerio/ops/commit/af29547a92b8777e4fc8fc09b269ae5481cacacb)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**runner**) mark RunnerEvent and StepStatus/StepLine/ErrorDetail non_exhaustive - ([e61fef8](https://github.com/rsvalerio/ops/commit/e61fef8203e4d0864ab189d4f9017522c759858a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner/command**) Arc cwd/vars on spawn path, return Result from build_command, surface spawn errors and abort drain on fail_fast - ([721f4ca](https://github.com/rsvalerio/ops/commit/721f4ca6dedb030580eabeea21aaa0ae5adf4719)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme/step-line**) trim StepLineTheme trait surface to the methods callers use - ([e9e5fd1](https://github.com/rsvalerio/ops/commit/e9e5fd1f7cd260657699d7c9c2673dcd5dfc5062)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close wave 39 code-review tasks - ([0c0c6c6](https://github.com/rsvalerio/ops/commit/0c0c6c64c05d45fd39943c3b97c17ff73db1bcb8)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.21.0](https://github.com/rsvalerio/ops/compare/f7efafb1496f4a4f2213476e949e824494ca2634..v0.21.0) - 2026-04-28
#### 🚀 Features
- (**core/config**) expose atomic_write for cross-crate reuse - ([45c2c35](https://github.com/rsvalerio/ops/commit/45c2c3523bb6e2c26c98b7289ddac9352b787ee3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) log .git pointer read errors at debug - ([af3c268](https://github.com/rsvalerio/ops/commit/af3c2686cae4d2937043ab2c1faafae4cbe516ca)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) surface registry, hook, theme, and OPS_LOG_LEVEL errors visibly - ([7611851](https://github.com/rsvalerio/ops/commit/7611851136d0483666f1bf2ac1f1741ff9eabfa7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/help**) stop is_toplevel_help scan at -- separator - ([8eef6c7](https://github.com/rsvalerio/ops/commit/8eef6c7eef7cd0f38f56a07e452c53bf76d9bd67)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) log atomic_write tmp cleanup failure on rename error - ([bff1aee](https://github.com/rsvalerio/ops/commit/bff1aee065191cefdf261c33cb8894462066b174)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/stack**) cap detect walk at MAX_DETECT_DEPTH - ([e317ba9](https://github.com/rsvalerio/ops/commit/e317ba90af05595656b3db99f9a792442924168b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) tighten origin-section header parser and owner/repo allowlist - ([2683610](https://github.com/rsvalerio/ops/commit/26836100e730738c27bb0defcdcb05dc96d78dde)) - [@rsvalerio](https://github.com/rsvalerio)
- (**go/about**) strip inline // comments from go.work use directives - ([36b6d8c](https://github.com/rsvalerio/ops/commit/36b6d8cb5b5d3750d145787f647ddf7bafb4f720)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java/gradle**) handle multi-arg includes, bare-method description, properties separators - ([f4444aa](https://github.com/rsvalerio/ops/commit/f4444aa004ffb1b2b6757099dda613431b11c30d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java/maven**) tolerate missing pom, skip container sections, separate name/artifactId - ([77205d6](https://github.com/rsvalerio/ops/commit/77205d68cb7bff53eb8ca3b399fb662178c1469a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node/about**) split workspace includes/excludes and log unit parse errors - ([66dba0b](https://github.com/rsvalerio/ops/commit/66dba0b6a1cad0c4514460dc611cd7bf918073bc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node/about**) detect bun in packageManager field - ([8574f19](https://github.com/rsvalerio/ops/commit/8574f19e4d8123c47819e16ef672e5d285a88a62)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node/about**) wrap email-only person in angle brackets - ([c4664b9](https://github.com/rsvalerio/ops/commit/c4664b936e6d67f0b7d6eec486e7ef27c2f14cfd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python/about**) log pyproject parse errors in units provider - ([4aca2b7](https://github.com/rsvalerio/ops/commit/4aca2b7fe4866cce2c17d4bfc7fd248196a05557)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**cli/registry**) drop per-iteration registry snapshot in register_extension_commands - ([0b87d84](https://github.com/rsvalerio/ops/commit/0b87d84e6db375107a1d5672dd23ad25d3d4905e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java/about**) cache field list via OnceLock - ([c6c1616](https://github.com/rsvalerio/ops/commit/c6c16169374d923722d421c1b9040cab3dae0087)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**cargo-toml**) document and test workspace=false InheritableField - ([f1c5054](https://github.com/rsvalerio/ops/commit/f1c50541ec2a9f8ebdd87dcc1f1ca96c29223c08)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**run-before-commit**) pin lossy git stderr decode behaviour - ([79dc5e4](https://github.com/rsvalerio/ops/commit/79dc5e444abbe6d3c79e9c478eb5b65606428e99)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) add shared identity-provider and workspace-glob helpers - ([29c9a7f](https://github.com/rsvalerio/ops/commit/29c9a7f52c80ecb9b15e5238ca75859b2559a4d3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) collapse run-before-{commit,push} cmd modules into pre_hook_cmd - ([2b739c7](https://github.com/rsvalerio/ops/commit/2b739c777aa87c03e539bab858391a7f49c43aa0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/init**) delegate force-overwrite to ops_core atomic_write - ([f69038c](https://github.com/rsvalerio/ops/commit/f69038c81c0de3d367a86ab1f289ea53dc0cb5a2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/new-command**) use shlex to honour quoted arguments - ([dbb885a](https://github.com/rsvalerio/ops/commit/dbb885aee27db8690fb7adf122f8e82dde07b704)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli/run**) split run_commands into raw/display helpers and warn on nested parallel - ([1cc2fb2](https://github.com/rsvalerio/ops/commit/1cc2fb2c94851252170c57db517d01164cf28fb8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) split tests.rs into per-area submodules - ([7da632f](https://github.com/rsvalerio/ops/commit/7da632f500c47fbd1a436bc87415fd9c1e42ea39)) - [@rsvalerio](https://github.com/rsvalerio)
- (**go/about**) share go.mod parser, parse block-form replace, strip // comments - ([c1e6f11](https://github.com/rsvalerio/ops/commit/c1e6f119103f09cda16bfbd694df12b19caa9cf5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**go/about**) extract go.work parser and adopt shared identity - ([1785138](https://github.com/rsvalerio/ops/commit/1785138962ee1b0c70f059538d0fe8c1a5ed4bd9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java/about**) split maven into module and adopt shared identity - ([0717e51](https://github.com/rsvalerio/ops/commit/0717e51948c6db4b3a878ec4d304dd5bf461ba18)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node/about**) rewrite git+ssh repo URLs to https and exhaust PackageJson literal - ([9f3cbd7](https://github.com/rsvalerio/ops/commit/9f3cbd744bdb93f7a952a737b0674276ba05eb4c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node/about**) split package_json/package_manager and adopt shared identity - ([c8a8898](https://github.com/rsvalerio/ops/commit/c8a8898ec8a9afd14be561fbddde2b2e376c441d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python/about**) case-insensitive pick_url and labelled license file - ([2de8ca5](https://github.com/rsvalerio/ops/commit/2de8ca5cf0fd49f90dfada5227039af5a2c5ff0f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python/about**) tighten pyproject parser and adopt shared identity - ([01dadf1](https://github.com/rsvalerio/ops/commit/01dadf10863b1151076590546d48502fb5892ab2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) dedupe sensitive-env warn/redact pattern sources - ([46ae3be](https://github.com/rsvalerio/ops/commit/46ae3be6202a1098895c9196816631ad462541c3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust/about**) tighten coverage/identity/query/units - ([e050b84](https://github.com/rsvalerio/ops/commit/e050b8404b4e7a74cc3a710fa2439182ade981fd)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close wave 38 code-review tasks - ([49e1dcf](https://github.com/rsvalerio/ops/commit/49e1dcf0a9aae734a7fa22669c9096be40c3a0da)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 34 code-review tasks - ([3a43be1](https://github.com/rsvalerio/ops/commit/3a43be1e30ffae52eefd88d3c62a08547ea84d55)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 37 code-review tasks - ([46ad460](https://github.com/rsvalerio/ops/commit/46ad46055161499d0c431424164b0467b3d75eeb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 40 code-review tasks - ([3bb517e](https://github.com/rsvalerio/ops/commit/3bb517ed84ea087fe69cfc0a8b092dadfc260db7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) add wave 33-40 code-review task files - ([ee5b2cc](https://github.com/rsvalerio/ops/commit/ee5b2cc2008acbd1ac176d407ede09ca42732160)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 28 code-review tasks - ([c6353d2](https://github.com/rsvalerio/ops/commit/c6353d2694414d572f7fa01d20354e100bbb717c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) pin shared deps via workspace.dependencies - ([f7efafb](https://github.com/rsvalerio/ops/commit/f7efafb1496f4a4f2213476e949e824494ca2634)) - [@rsvalerio](https://github.com/rsvalerio)
- (**workspace**) centralise binary deps via workspace.dependencies - ([c210178](https://github.com/rsvalerio/ops/commit/c2101786facd5b25df3c9b74600b23b70e5b74a7)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.20.3](https://github.com/rsvalerio/ops/compare/161ac844d7cb1eba967ba08d869acb081c312ab4..v0.20.3) - 2026-04-27
#### 🐛 Bug Fixes
- (**cargo-update**) trace cargo-update lines that match no known verb shape - ([4762520](https://github.com/rsvalerio/ops/commit/47625206e81f5529e9cae9a14edb789de60b0c8b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) document dry-run redaction false-negatives and cover key-match path - ([f34afba](https://github.com/rsvalerio/ops/commit/f34afbaf85461afc6d1a9ab8c2af361094114a21)) - [@rsvalerio](https://github.com/rsvalerio)
- (**clippy**) move test module to file end and bind must_use LoadResult - ([baa33fd](https://github.com/rsvalerio/ops/commit/baa33fdba462d246849eae0f33f79afd4baf9207)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) shell-quote args in display_cmd and expanded_args_display - ([febb060](https://github.com/rsvalerio/ops/commit/febb06005436c9e8d626433ceb95c44101af18f1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/expand**) warn-log lookup errors instead of silently passing input through - ([23713da](https://github.com/rsvalerio/ops/commit/23713da3d285303b6e59c3d4edd8bc0f9f4de3e8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) surface cargo-deny configuration errors and table-drive ensure_tools - ([92710a5](https://github.com/rsvalerio/ops/commit/92710a5c7865bf6cf9efc187c93eece8376b3003)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) build run_deps context from user config instead of Config::default - ([2ff924e](https://github.com/rsvalerio/ops/commit/2ff924eaad38994835f948399a94c0755f4495c7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) make staged JSON cleanup best-effort symmetric to sidecar - ([ba1fe59](https://github.com/rsvalerio/ops/commit/ba1fe59b5716c3d6c44dc002d7e7ad92c398efd8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) hold lock across create+count and drop misleading top-row fallback - ([452193c](https://github.com/rsvalerio/ops/commit/452193c4b36786bb348c166cd3428eea5c17b613)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) tighten SQL identifier and path validation across query module - ([512ade0](https://github.com/rsvalerio/ops/commit/512ade0714a738944a94db37472256d13e128007)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) correct SharedError doc comment and tighten clone test - ([007890d](https://github.com/rsvalerio/ops/commit/007890da638f3183f0a22f222774e0fb9a295e29)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) mark ExtensionInfo/Context non_exhaustive and warn on duplicate registrations - ([a178951](https://github.com/rsvalerio/ops/commit/a17895142253c53e32c98aa513a279f6bd34d19c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) match remote section header case-insensitively - ([a02ef2b](https://github.com/rsvalerio/ops/commit/a02ef2ba930481befe7f8a53c8dcf84c2814f791)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) bound parent traversal in gitdir pointer - ([c8837a4](https://github.com/rsvalerio/ops/commit/c8837a4413e1c645ec92cf29c9bc9587186d73aa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) require non-hex char in looks_like_aws_key - ([3f2a17b](https://github.com/rsvalerio/ops/commit/3f2a17b775adcf3ce4ec70f19f63355ec684a90c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-about**) share query_project_languages and surface DuckDB query failures - ([3b20af3](https://github.com/rsvalerio/ops/commit/3b20af35b9303ed22b164c149f6e83113543c64a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) handle multi-line rustup show active-toolchain output - ([ac3485d](https://github.com/rsvalerio/ops/commit/ac3485deae216ba9408e915ecd65eaf84b508405)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) validate cargo install args and walk PATH in-process - ([1c6ce66](https://github.com/rsvalerio/ops/commit/1c6ce66eadecf32c394a4817a863ec7f1d47cf76)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚡ Performance
- (**duckdb**) bind per-crate paths via params_from_iter without intermediate Vec - ([85d734f](https://github.com/rsvalerio/ops/commit/85d734fd7bd64c9e3c6281be1fcccb8b53f029e7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**metadata**) hold cargo metadata as Arc<Value> and share from context - ([8b582a9](https://github.com/rsvalerio/ops/commit/8b582a9c48195cd75b7cbc4551552c19d5b856fa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) cache TTY/NO_COLOR gate and widen strip_ansi coverage - ([161ac84](https://github.com/rsvalerio/ops/commit/161ac844d7cb1eba967ba08d869acb081c312ab4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tools**) replace subprocess polling loop with wait_timeout - ([0ddc661](https://github.com/rsvalerio/ops/commit/0ddc66190c5572cc39b226ca94f69a0bc2de52b6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**metadata,test-coverage**) replace /nonexistent path with tempdir-derived missing path - ([7d02d80](https://github.com/rsvalerio/ops/commit/7d02d807a71e4d4abc45b9d63962c16d6d189964)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) derive is_tty from caller writer instead of stdout - ([062a785](https://github.com/rsvalerio/ops/commit/062a785485684fc5cb4f2b830efffeea19562fdf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) collapse run options into struct and share load_config-or-default helper - ([8d84425](https://github.com/rsvalerio/ops/commit/8d84425d3520860eb77946192802c3ded06bf6da)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) remove unused Config::build_alias_map - ([842b6fe](https://github.com/rsvalerio/ops/commit/842b6fe1b648679fd850e6692dc0167a760d8a09)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core/config**) split mod.rs into commands and overlay submodules - ([4354ee8](https://github.com/rsvalerio/ops/commit/4354ee8cced1bfe0d7097ab72055317ee39e00f9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) centralize EnvGuard behind test-helpers feature - ([ecba616](https://github.com/rsvalerio/ops/commit/ecba616a005f256c21a8557c3f0ecdf60465124e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) split tests.rs into per-concern submodules - ([7a7aa9d](https://github.com/rsvalerio/ops/commit/7a7aa9d780e504cf7ffff39849807c91ecea3c65)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) require command_ids in BoxSnapshot and drop test-only fallbacks - ([60fc024](https://github.com/rsvalerio/ops/commit/60fc024948a1f6d0736996d5eb40f754007b4af1)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) close wave 32 code-review tasks - ([49b3425](https://github.com/rsvalerio/ops/commit/49b3425ad7d212980db013fad0fc7e4a66581225)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 31 code-review tasks - ([54277e4](https://github.com/rsvalerio/ops/commit/54277e4abc23474716aea85a1046449c5e3024c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 30 code-review tasks - ([a113150](https://github.com/rsvalerio/ops/commit/a11315040496243e25902fadfd4a2ccdd1a11415)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) close wave 29 code-review tasks - ([4168ada](https://github.com/rsvalerio/ops/commit/4168ada6a73a6c7a4c61564d71b184eec4cf6619)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.20.2](https://github.com/rsvalerio/ops/compare/03426d7d2d8c08761c89d595feb10343d8791819..v0.20.2) - 2026-04-27
#### 🐛 Bug Fixes
- (**about-extensions**) collapse manifest exists-then-read into a single read - ([33fa6ab](https://github.com/rsvalerio/ops/commit/33fa6abb16cac68ac52d8f434d4411e7732665e3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) close TOCTOU and uniquify temp names in atomic_write and ops init - ([e985ca7](https://github.com/rsvalerio/ops/commit/e985ca7788543ff997a3af0e373f468fc1b727b5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) saturate numeric conversions to avoid overflow and panics - ([39ab1e2](https://github.com/rsvalerio/ops/commit/39ab1e2193c899f06391479ea9469b8832fe433d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) reject symlinked HEAD when probing git directory - ([1ee0804](https://github.com/rsvalerio/ops/commit/1ee0804cec496f80d36e9e0588b6151da32222ea)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner-command**) harden cancellation, panic handling, and event delivery - ([7a26274](https://github.com/rsvalerio/ops/commit/7a262743fddce92991c787e7b0cc99cc072a3e15)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-extensions**) bound workspace ancestor walk and parse upgrade table by columns - ([cced391](https://github.com/rsvalerio/ops/commit/cced3918562f2c52b66af3ae886d1a2c0450d231)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) guard format_duration and share step prefix layout - ([c394f61](https://github.com/rsvalerio/ops/commit/c394f61ec1294a9250d14f3a91b615af7d75c8b0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**agents**) slim root AGENTS.md and add core scope guide - ([03426d7](https://github.com/rsvalerio/ops/commit/03426d7d2d8c08761c89d595feb10343d8791819)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**runner-display**) extract ProgressState submodule - ([3eac3ab](https://github.com/rsvalerio/ops/commit/3eac3abfaf15761c8edb8cd11bddfe8553e56c7f)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add wave 25-32 code-review tasks and plans - ([a0678aa](https://github.com/rsvalerio/ops/commit/a0678aaca61316649c25799f68c93097bfaf76d9)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.20.1](https://github.com/rsvalerio/ops/compare/dbcbdcc516639693714244161c81792841947278..v0.20.1) - 2026-04-25
#### 🐛 Bug Fixes
- (**rust-about-ext**) remove stale identity.rs after module split - ([750967a](https://github.com/rsvalerio/ops/commit/750967a13a01db22243f2998c3a5d32fcb4f8c9d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about-extensions**) improve project detection across languages - ([9848029](https://github.com/rsvalerio/ops/commit/9848029cdd1ac430d54e9092c716bc77ec703396)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add subprocess module and improve utilities - ([5b08f3f](https://github.com/rsvalerio/ops/commit/5b08f3fdfc31447e66c0de52375bcd6d06aad60f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) improve git provider and utilities - ([c5cbb7f](https://github.com/rsvalerio/ops/commit/c5cbb7fff8e4eb5db4125c26faf338b86f6855a6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) modularize into focused files - ([8746f54](https://github.com/rsvalerio/ops/commit/8746f54a34322d8d1ccfd5e1d34a9ee1683d0e58)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner-command**) split exec and mod into focused modules - ([dbcbdcc](https://github.com/rsvalerio/ops/commit/dbcbdcc516639693714244161c81792841947278)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-extensions**) improve tooling and modernize identity handling - ([d909ca0](https://github.com/rsvalerio/ops/commit/d909ca0221ef5d1f9b1003311639731d10d1f501)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add wave 18-24 code-review tasks and plans - ([0b68c67](https://github.com/rsvalerio/ops/commit/0b68c67e8d0c303c9124183087e2ac4353810ec5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) update lock file - ([10a5707](https://github.com/rsvalerio/ops/commit/10a570734481261d5ef529a31e2142c86c6a989f)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.20.0](https://github.com/rsvalerio/ops/compare/ee0369f0f478025d48a31c1cf4acb05fd1bf082e..v0.20.0) - 2026-04-23
#### 🚀 Features
- (**core,theme**) add ui, config edit, and theme resolve modules - ([0034fd1](https://github.com/rsvalerio/ops/commit/0034fd14f57536cbf032ba462de8cb1986fe3aa4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**registry**) extract command registry for better code organization - ([e0b499d](https://github.com/rsvalerio/ops/commit/e0b499dfa944cda88d69d2d97f4c4e5ec14598c6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- fix code example fence syntax and runnable examples - ([efe1e2b](https://github.com/rsvalerio/ops/commit/efe1e2bf5b45636052aa3aca5e2f03e8d1f305ad)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- remove ops CLI dependency from workflow steps and add install job - ([1fb0ac4](https://github.com/rsvalerio/ops/commit/1fb0ac41781aae712da4a610f545f824c8e453b3)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) use new edit_ops_toml and ui modules for error handling - ([d4bd1bb](https://github.com/rsvalerio/ops/commit/d4bd1bbc8b7f9118dcb909aff68ef6979e98b554)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-ext**) improve card rendering and coverage reporting - ([fd3442a](https://github.com/rsvalerio/ops/commit/fd3442a39d273917be8e4ea98886e78cb824c648)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) improve command dispatch and error handling - ([8e849de](https://github.com/rsvalerio/ops/commit/8e849dec0af4d5b48d10124153156331d0f642dc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) improve merge logic and handle parse errors - ([d3c1127](https://github.com/rsvalerio/ops/commit/d3c11277ba86f06367da75f6da4ee6ab736b7b85)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) improve error handling and export edit_ops_toml - ([deab901](https://github.com/rsvalerio/ops/commit/deab90156ae05e34a2d812eb39d0ce758b597143)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) improve stack, table, and test utilities - ([a799ff0](https://github.com/rsvalerio/ops/commit/a799ff0944086cf79fe8e70da5db88262268e921)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add ui exports and improve output handling - ([27d3786](https://github.com/rsvalerio/ops/commit/27d3786fb968d9af3661d3392f4876f0df53e2cc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**crate**) unify error types and improve CLI extension handling - ([991c3c0](https://github.com/rsvalerio/ops/commit/991c3c01790734f27ba1c4867f3a8ac27d6b0a6a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**display**) improve output formatting and terminal handling - ([0eefe92](https://github.com/rsvalerio/ops/commit/0eefe92e58cff55dd54b66fc58139a9bfdd04b76)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) add SQL validation helpers, improve error handling, and refactor schema - ([621f128](https://github.com/rsvalerio/ops/commit/621f128cff9c17cb3a9dbb274e2f503f0b9bf08a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb-ext**) improve SQL ingest and query logic - ([e60e2c2](https://github.com/rsvalerio/ops/commit/e60e2c27c0bf204e140a56abebd8cc41faa1a92c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) update data registration and tests - ([9355d74](https://github.com/rsvalerio/ops/commit/9355d7412ec1c2be431b9651ce35a02725b3b41d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) improve error handling, critical section scoping, and dependencies - ([c5b53ad](https://github.com/rsvalerio/ops/commit/c5b53adc84b250e929336aa22e036f651104e749)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git-ext**) improve git provider - ([b23f85e](https://github.com/rsvalerio/ops/commit/b23f85e02590b0fbe428d0220025e804581402e7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**go-about-ext**) improve Go project analysis - ([1c6fb78](https://github.com/rsvalerio/ops/commit/1c6fb780290f7bc8dbfcd79a7ca700c3bd53c9be)) - [@rsvalerio](https://github.com/rsvalerio)
- (**help**) improve category handling and command filtering logic - ([7b228c0](https://github.com/rsvalerio/ops/commit/7b228c083c2c64fc87f00ee53669cdff8c0b5c88)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) use new edit_ops_toml infrastructure - ([dd3674f](https://github.com/rsvalerio/ops/commit/dd3674f0edc5452b44bf333590de271697dedaba)) - [@rsvalerio](https://github.com/rsvalerio)
- (**identity**) improve project identity card rendering - ([67cf8a4](https://github.com/rsvalerio/ops/commit/67cf8a4a8bc8ada36e92de8ca8bd03ef0dd0f9ee)) - [@rsvalerio](https://github.com/rsvalerio)
- (**java-about-ext**) improve Java build tooling detection - ([031fb87](https://github.com/rsvalerio/ops/commit/031fb87377066147bba65d667e75231b427a8799)) - [@rsvalerio](https://github.com/rsvalerio)
- (**new-command**) use new edit_ops_toml infrastructure - ([611e482](https://github.com/rsvalerio/ops/commit/611e482e06a14c5e5889cb98c691846e0eaa43d0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node-about-ext**) improve Node project analysis - ([7845c0f](https://github.com/rsvalerio/ops/commit/7845c0f1ff5d0767a4b4ff1f67e1138d478fa4c6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python-about-ext**) improve Python project analysis - ([26bf9f2](https://github.com/rsvalerio/ops/commit/26bf9f2ab3596fa00208bae3cb1c267a4fcdbc98)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run-cmd**) improve error reporting and dry-run display - ([392e5c1](https://github.com/rsvalerio/ops/commit/392e5c1bc15d0ade416185b220fb7051de33825a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) improve command execution and error handling - ([9b817b4](https://github.com/rsvalerio/ops/commit/9b817b4baf7dcff92ca1b592f16d39d4c1dc4c9a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-about-ext**) improve Rust crate detection - ([5ce6bc4](https://github.com/rsvalerio/ops/commit/5ce6bc432b389b9e248f7b85e2e95bffdab6d2f6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-exts**) improve Rust tooling integration - ([ff5b98c](https://github.com/rsvalerio/ops/commit/ff5b98cdf588313334b174da4be1c5c9442b634f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) improve configurable theme and step line rendering - ([e8ced65](https://github.com/rsvalerio/ops/commit/e8ced65dc644d14009694241fff27b935d1292c8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) use new edit_ops_toml and theme resolve infrastructure - ([621425e](https://github.com/rsvalerio/ops/commit/621425ed6f56e98d86b3e49f99ceb6f7b77cadc9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**tokei-ext**) improve lines-of-code analysis - ([7257635](https://github.com/rsvalerio/ops/commit/72576350e42ebae49c50bf9457259740f8a33ca9)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) update task status for wave 5 tasks and mark waves 15-17 in progress - ([66858c6](https://github.com/rsvalerio/ops/commit/66858c68778cdf6561e87f0f1ec020cf55b383e8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) mark code-review wave 14 findings as complete - ([ee0369f](https://github.com/rsvalerio/ops/commit/ee0369f0f478025d48a31c1cf4acb05fd1bf082e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) add --ignored flag to default test command - ([5c0138d](https://github.com/rsvalerio/ops/commit/5c0138d5deac630ad47088bdd36cc920a2378a49)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) update lock file - ([bfaf82a](https://github.com/rsvalerio/ops/commit/bfaf82ae1f483daebffe2cef12ca74f2c6bb65ca)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) add dependencies for new infrastructure modules - ([8ec3efa](https://github.com/rsvalerio/ops/commit/8ec3efabefa5a9a4c5278280ec8108a90ec94613)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.19.0](https://github.com/rsvalerio/ops/compare/d1a7251c8e89b62edb4de87f4cc507061220bd32..v0.19.0) - 2026-04-23
#### 🚀 Features
- (**cli**) warn when --raw forces sequential execution - ([9e31914](https://github.com/rsvalerio/ops/commit/9e319143c56c25d389883a9cab3394c93456b076)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) add --raw flag for direct terminal passthrough - ([344f20e](https://github.com/rsvalerio/ops/commit/344f20e8715888e2c5e898545fb2347f74860f8d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) enhance find_git_dir with worktree support and symlink protection - ([e3f4c40](https://github.com/rsvalerio/ops/commit/e3f4c40e685e3369fd48dfcd328c75bdbee73f6a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hook-common**) add HookConfig constructor and impl_hook_wrappers macro - ([854b465](https://github.com/rsvalerio/ops/commit/854b4656f7e28933b4c3516629833978bdc072f3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) add raw mode execution with inherited stdio - ([d1a7251](https://github.com/rsvalerio/ops/commit/d1a7251c8e89b62edb4de87f4cc507061220bd32)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) add error block frame color styling - ([b6817e5](https://github.com/rsvalerio/ops/commit/b6817e5ee20e510e511f468027900e0f15644bdd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) honor NO_COLOR environment variable - ([5bef6be](https://github.com/rsvalerio/ops/commit/5bef6bed0ed448f2fb1773589a429100880e5401)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**git**) add scheme allowlist, host validation, and credential stripping for remote URLs - ([5eebeaa](https://github.com/rsvalerio/ops/commit/5eebeaacb344f9ec1d56fe6f3d39c937a105a607)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**readme**) add stack parity matrix and clean TODOs - ([3b1141c](https://github.com/rsvalerio/ops/commit/3b1141cfdaa2883c1e066469e0e78fb184642588)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) introduce HookDispatch struct and deduplicate skip/prompt/dispatch logic - ([cfbc93b](https://github.com/rsvalerio/ops/commit/cfbc93b8d0758e0760e373d1b40ca54bf23dff87)) - [@rsvalerio](https://github.com/rsvalerio)
- (**hooks**) use impl_hook_wrappers macro in run-before-commit and run-before-push - ([8d1ba7f](https://github.com/rsvalerio/ops/commit/8d1ba7f71d6cda1d54aa62bd5e9f3a87f15b65cf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) extract timeout and resolution helpers - ([f123296](https://github.com/rsvalerio/ops/commit/f1232968f820096ac4ddbb74f8353dc5edd960df)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add code-review findings and wave plans for waves 13-17 - ([0abd9cc](https://github.com/rsvalerio/ops/commit/0abd9cc6291460a08faaa429f0a7743e7e0fde0f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) add todo command to ops.toml - ([6705279](https://github.com/rsvalerio/ops/commit/67052797b37d0bd165b5bff0cc585907fa883180)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) update crates.io dependencies - ([85ae129](https://github.com/rsvalerio/ops/commit/85ae129dc5d24928b54f46b22c886636e70fceb8)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.18.1](https://github.com/rsvalerio/ops/compare/f44e91fd623b0a6d98fbe3c8f0a2e3fc666cd3ac..v0.18.1) - 2026-04-20
#### 🐛 Bug Fixes
- (**cargo-toml**) remove redundant map_err DataProviderError conversions - ([8be5970](https://github.com/rsvalerio/ops/commit/8be59706a2cd9a7decb02a4d595f808e59553b59)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) validate and quote SQL identifier in ingestor COUNT query - ([b8357bb](https://github.com/rsvalerio/ops/commit/b8357bb2419e262a11fc4004aaaa4ce89e1dc0a3)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**runner**) replace wall-clock timing with rendezvous in parallel execution test - ([fc40815](https://github.com/rsvalerio/ops/commit/fc40815fe6d958137baa48594d22af90f2fee4fb)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) extract typed structs and consolidate field resolution in identity provider - ([0dd893f](https://github.com/rsvalerio/ops/commit/0dd893fd098dff5d99cc06957cfc82b55574d0f9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) extract dispatch, help, and run_cmd into dedicated modules - ([a6a1fbd](https://github.com/rsvalerio/ops/commit/a6a1fbd24aa9bf1ba4fe343c4ec749f44bdf6d18)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) extract project_identity into submodules - ([00419a7](https://github.com/rsvalerio/ops/commit/00419a7e565c50e49d729bfbf148090824973905)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) extract query.rs into focused SQL submodules - ([c64bffa](https://github.com/rsvalerio/ops/commit/c64bffa4671f0ef20af873e53ab3bc035ae0e392)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) extract display into submodules - ([fc638d8](https://github.com/rsvalerio/ops/commit/fc638d8d59210bbdce18148ffaf8a0704a0b3b3d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**rust-tools**) extract lib.rs into install, probe, tests, and timeout modules - ([5302507](https://github.com/rsvalerio/ops/commit/5302507eeccf7a83ec7a4425d2633b158107098b)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) add code-review findings and wave plans for waves 11–12 - ([5614c7b](https://github.com/rsvalerio/ops/commit/5614c7b6d987b3cf535a92dfd27abb7f1168675d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) mark code review waves 5–10 as Done - ([f44e91f](https://github.com/rsvalerio/ops/commit/f44e91fd623b0a6d98fbe3c8f0a2e3fc666cd3ac)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.18.0](https://github.com/rsvalerio/ops/compare/f1fc9ef05e345f92189305b206c8dc652305ac07..v0.18.0) - 2026-04-19
#### 🚀 Features
- (**about**) enrich language stats with per-language LOC, files, and percentages - ([c36a458](https://github.com/rsvalerio/ops/commit/c36a458c839f29c1ae35dacf696c202e1a6be6fb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) use ops-git for repository URL across stack extensions - ([dd31eea](https://github.com/rsvalerio/ops/commit/dd31eeaccf2591360c7b633b3e493f8495777dfa)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) redesign project identity with stack-aware fields and per-language emoji - ([ca94855](https://github.com/rsvalerio/ops/commit/ca948552b01d1d7cd58805e50405fc60bc2da71f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) alias lint to clippy in Rust and vet in Go defaults - ([0c59719](https://github.com/rsvalerio/ops/commit/0c597198fd59dca4781fdf0dbdd8bc05f9cb510c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add 7-command baseline to all stack default configs - ([01787a1](https://github.com/rsvalerio/ops/commit/01787a136c6c0a077fa685f0aed2a7f02331acb6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**git**) add ops-git extension for repository detection - ([f1fc9ef](https://github.com/rsvalerio/ops/commit/f1fc9ef05e345f92189305b206c8dc652305ac07)) - [@rsvalerio](https://github.com/rsvalerio)
- (**node**) add about-node extension for project identity and units - ([78705b1](https://github.com/rsvalerio/ops/commit/78705b1e830e4799a3f0dc49e49e5d6e5e28d0da)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python**) add about-python extension for project identity - ([1510e44](https://github.com/rsvalerio/ops/commit/1510e44c5343f536605af8bd5977c127d1d76e35)) - [@rsvalerio](https://github.com/rsvalerio)
- (**python**) restructure default commands around uv workflow - ([35b7835](https://github.com/rsvalerio/ops/commit/35b783587cd5813d42c9e63c3958c3bd3130a443)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) add live bottom border and command-IDs header to boxed layout - ([b003c6c](https://github.com/rsvalerio/ops/commit/b003c6cd6ceeff3db4667ddb51ce9c0a519b447c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**about**) map subprojects key to package emoji - ([524a79c](https://github.com/rsvalerio/ops/commit/524a79c01851dbb6ec8b6ebbc8dfc48c6c403ee7)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) remove spurious leading blank line in card render - ([3c7e4b9](https://github.com/rsvalerio/ops/commit/3c7e4b98dbd1d472ec2be26c55ea027ce6ffd79b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) drive progress glyphs from step status for parallel plans - ([cc00bcb](https://github.com/rsvalerio/ops/commit/cc00bcbbb2c9e4d723d088f59bef3655371486fc)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) add right rail to running-row template with fixed-width elapsed - ([bb1883d](https://github.com/rsvalerio/ops/commit/bb1883d65c13a3b65aef08b71b87fb67114e49af)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) prevent step-line border overshoot when duration is present - ([e11580a](https://github.com/rsvalerio/ops/commit/e11580a7f13da590395255480b2d0a4b2f4619ea)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- update command reference and stack defaults guide - ([e562e4a](https://github.com/rsvalerio/ops/commit/e562e4a033db8e60f2bab961a6bd8ed279a5346e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) register ops-git and categorize hook commands as Setup - ([ccd3b00](https://github.com/rsvalerio/ops/commit/ccd3b002f78d2b3e80382335b93bcd5bd5c83fd1)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) mark CROSS-STACK-1 and CROSS-STACK-2 tasks as Done - ([e846a21](https://github.com/rsvalerio/ops/commit/e846a21995ea94507797e6f0e8425c484ff630bd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) add cross-stack task definitions - ([278c585](https://github.com/rsvalerio/ops/commit/278c5851450f6d96cdb1cbbc62e717f31ac7e04b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) switch default theme to studio - ([54d42d1](https://github.com/rsvalerio/ops/commit/54d42d1a467007384bd1c2d279595b596809051d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump duckdb to 1.10502 - ([cd1108b](https://github.com/rsvalerio/ops/commit/cd1108b58150318cb419ac08bc002657235d06be)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump ops-git to 0.17.0 - ([a6c648f](https://github.com/rsvalerio/ops/commit/a6c648f51dc0ef09f59594a54097a19913d9839a)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.17.0](https://github.com/rsvalerio/ops/compare/8d5782c941dad96f203b0983ffa44f484eab2709..v0.17.0) - 2026-04-18
#### 🚀 Features
- (**about-go**) add project_units data provider for Go modules - ([36195aa](https://github.com/rsvalerio/ops/commit/36195aaf79d7dd6be9d101ae54d50e433e3a193d)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add ProjectUnit, CoverageStats, and deps data types for about subpages - ([6d0e913](https://github.com/rsvalerio/ops/commit/6d0e9134a8c61be7f86e36f98c85af63a9331f4a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) add boxed layout, ANSI styling, and flux/studio themes - ([f2084d4](https://github.com/rsvalerio/ops/commit/f2084d473881cb6e09cd243e493a2a4b0199945c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) add boxed layout, ANSI styling, and flux/studio themes - ([d889b1d](https://github.com/rsvalerio/ops/commit/d889b1dc8a6047b8d416c1c9ea9f0528129e5c89)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) extract cards, coverage, deps, and units into generic extensions/about - ([b67bc57](https://github.com/rsvalerio/ops/commit/b67bc576251254081dcd4710cd6cb1729c97323f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) simplify about subpage routing to use generic ops_about calls - ([69ea84c](https://github.com/rsvalerio/ops/commit/69ea84cbabe03d276e4cae832532ca5f1d0be330)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli,runner**) extract hook logic and simplify command execution - ([16852fa](https://github.com/rsvalerio/ops/commit/16852fae5413fcc64215fc625dee728906188f69)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) improve config loading, stack, and project identity - ([8cf757c](https://github.com/rsvalerio/ops/commit/8cf757c4c9cbffb20388e0d29e9e477ca3365d8f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) simplify query, ingest, validation, and error handling - ([9370cae](https://github.com/rsvalerio/ops/commit/9370cae7c6859fcd284d44e199c23766fc29de82)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) simplify about, run-before-commit, run-before-push, and tokei - ([076a4b4](https://github.com/rsvalerio/ops/commit/076a4b477c8987d8cac38c3baaa26cb5f49658fb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust**) extract cargo-toml inheritance and simplify about, tools, test-coverage - ([4f1c09d](https://github.com/rsvalerio/ops/commit/4f1c09d871d03409a8914c264dbd4db9e61265ef)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) update task descriptions and add wave 5-10 plans - ([8d5782c](https://github.com/rsvalerio/ops/commit/8d5782c941dad96f203b0983ffa44f484eab2709)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ci**) update CI workflow and lockfile - ([c3c1fdc](https://github.com/rsvalerio/ops/commit/c3c1fdc73080bb05dcdc54e533a5bd6251af360e)) - [@rsvalerio](https://github.com/rsvalerio)
- update Cargo.lock - ([0b92247](https://github.com/rsvalerio/ops/commit/0b92247b75cb09517ece86251c8feb6dff976d7c)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.16.0](https://github.com/rsvalerio/ops/compare/f53d781aad8795eabb8ed1e33bdf6f83a3c3b2b9..v0.16.0) - 2026-04-17
#### 🚀 Features
- (**cli,runner**) add --tap flag to capture raw command output to file - ([5a783c0](https://github.com/rsvalerio/ops/commit/5a783c04aa3db11a731f7b1c8aeab07b2a82a37e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**core**) remove unused show_output config field - ([25e2b71](https://github.com/rsvalerio/ops/commit/25e2b7190be4c78f8e15c18961d53befc88f3250)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) archive completed analysis tasks (0023-0060) - ([f53d781](https://github.com/rsvalerio/ops/commit/f53d781aad8795eabb8ed1e33bdf6f83a3c3b2b9)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) consolidate code-review commands in .ops.toml - ([4028bff](https://github.com/rsvalerio/ops/commit/4028bff0a3f68a7c81c99221f1d62fe7c62e04d0)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.15.0](https://github.com/rsvalerio/ops/compare/e7bc4fee0f411fd102cbdfa0fff048e2467016c3..v0.15.0) - 2026-04-15
#### 🚀 Features
- (**config**) add show_output option for inline command output - ([f8b9a68](https://github.com/rsvalerio/ops/commit/f8b9a687acaf76d72514e40ae146688dff2015e2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add variable expansion for command specs - ([e7bc4fe](https://github.com/rsvalerio/ops/commit/e7bc4fee0f411fd102cbdfa0fff048e2467016c3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) wire variable expansion and show_output into execution pipeline - ([c98b13f](https://github.com/rsvalerio/ops/commit/c98b13ff067e4dd74d97ffd8e3c18c4d1d4bb34d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**about**) add tests for about and deps extensions - ([4eb8199](https://github.com/rsvalerio/ops/commit/4eb8199709f504ac54d9d5f882be186c3128b43f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) add unit tests for extension, hook, and init commands - ([830d6b1](https://github.com/rsvalerio/ops/commit/830d6b16420947104f0b36f4a3222c7161059217)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli,about-rust**) replace dashboard command with about subpages - ([7cca3a7](https://github.com/rsvalerio/ops/commit/7cca3a77013ea2202fa7e82038a77611feacfce6)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.14.0](https://github.com/rsvalerio/ops/compare/505910c2401bf7aa092869406ac4e6cc6243e551..v0.14.0) - 2026-04-15
#### 🚀 Features
- (**about**) add coverage refresh hints and improve crate metadata resolution - ([34a3154](https://github.com/rsvalerio/ops/commit/34a31545411f1ea6418a544265522ef2baf05d0e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) add configurable rendering and step line theme - ([e49c55d](https://github.com/rsvalerio/ops/commit/e49c55d6bb149352c111e9ee6775f374a2b261d0)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- (**extension**) update test suite - ([ba56951](https://github.com/rsvalerio/ops/commit/ba56951617b34b381546895481abb4b20cf1d731)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**gitignore**) update ignored files - ([c345da8](https://github.com/rsvalerio/ops/commit/c345da8ebacaa88af00a080df190dea9e0b8a375)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) simplify main.rs and extension commands - ([a234b65](https://github.com/rsvalerio/ops/commit/a234b654178d5b680c8413b8d29c9e7aa86b4d8c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add config merge and update identity/stack - ([3ef2806](https://github.com/rsvalerio/ops/commit/3ef28065a1c9cd765408cba35c3d314adf4a7bdb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) update about extensions - ([9e661bc](https://github.com/rsvalerio/ops/commit/9e661bc51b0d36d393b2bfba29fbcccb43431ae1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-java/about**) simplify about extension - ([d1138ae](https://github.com/rsvalerio/ops/commit/d1138ae564d3dbd676a75db82aeb0d1a02fef9cf)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/about**) decompose lib.rs into focused modules - ([1ed1c72](https://github.com/rsvalerio/ops/commit/1ed1c72ce4363baaebdba57459f0f22680c041e1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/deps**) extract metadata ingestor module - ([70f7d1d](https://github.com/rsvalerio/ops/commit/70f7d1db9dfc91391a6629a439a38d4ae9c8f9e3)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust/test-coverage**) extract ingestor module - ([7044598](https://github.com/rsvalerio/ops/commit/7044598c5883973a8b9637846077f9f3e5b076f1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/duckdb**) remove sql.rs and simplify lib.rs - ([0501d04](https://github.com/rsvalerio/ops/commit/0501d0472b36f628590cb9825d8a4ecd61fe1dfb)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions/hooks**) update run-before-commit and run-before-push - ([ceaea45](https://github.com/rsvalerio/ops/commit/ceaea45c7f2725db5bb467a5de5180b8cf59f2a4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) update command execution and display - ([efc188e](https://github.com/rsvalerio/ops/commit/efc188e8b3f39eec9fd9540e2c6e55140c99f0e4)) - [@rsvalerio](https://github.com/rsvalerio)
- (**theme**) simplify lib.rs - ([7007bd8](https://github.com/rsvalerio/ops/commit/7007bd85f75999d7af4c34d0cf7d3d291443b90f)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**backlog**) archive completed tasks - ([4544d71](https://github.com/rsvalerio/ops/commit/4544d7144fafd195802aa6d128528cd41c4fd779)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) add remaining analysis and refactor tasks - ([2c9cea0](https://github.com/rsvalerio/ops/commit/2c9cea0caf4042d1bf7d0407dd9f250c35f0817b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) add architecture and duplication analysis tasks - ([0a8047f](https://github.com/rsvalerio/ops/commit/0a8047f04cb7ff0325965414f68d3a905c7f90c0)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) add quality and security analysis tasks - ([0cbdd96](https://github.com/rsvalerio/ops/commit/0cbdd968b6b5b545dd2c89423be208408da19e60)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) update task descriptions - ([285ca62](https://github.com/rsvalerio/ops/commit/285ca62aa92793fa56febd69fe1f21299056e19a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**backlog**) move 22 completed tasks to archive - ([505910c](https://github.com/rsvalerio/ops/commit/505910c2401bf7aa092869406ac4e6cc6243e551)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cargo-toml**) fix extension cargo parsing - ([456dcfc](https://github.com/rsvalerio/ops/commit/456dcfc2a0b38a96acbc7ed8012990a1ce580f57)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) update dependencies and security config - ([3e49ce3](https://github.com/rsvalerio/ops/commit/3e49ce3eb7ed2dea431dc9e727029ceaeb1b711c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**test-coverage**) remove unused code - ([1c495c2](https://github.com/rsvalerio/ops/commit/1c495c2978c129004f9309eccbd5cc14f5bc019a)) - [@rsvalerio](https://github.com/rsvalerio)
- remove commit script - ([31c1164](https://github.com/rsvalerio/ops/commit/31c1164aa0ebf86695200e3bd6a3d10038319906)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.13.0](https://github.com/rsvalerio/ops/compare/3527e3e86ca59b23e3f3b616b178442aa4030e0f..v0.13.0) - 2026-04-12
#### 🚀 Features
- (**about**) add field visibility filtering and new metadata fields - ([b9bf9be](https://github.com/rsvalerio/ops/commit/b9bf9be5af05a5b1079a7cb3826df307e402f06c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about**) add setup command for interactive field configuration - ([3527e3e](https://github.com/rsvalerio/ops/commit/3527e3e86ca59b23e3f3b616b178442aa4030e0f)) - [@rsvalerio](https://github.com/rsvalerio)
- (**duckdb**) add queries for dependency count, coverage, and language detection - ([6a2ccd1](https://github.com/rsvalerio/ops/commit/6a2ccd11c8bbdf8994a6a9fb304c3a978e2a901a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions**) implement about metadata for language stacks - ([b42cb38](https://github.com/rsvalerio/ops/commit/b42cb38faeb0dd7ef7f65cfb6de7a5f841fb5a39)) - [@rsvalerio](https://github.com/rsvalerio)
- (**run**) support parallel execution and fail_fast settings from composite commands - ([06a74a4](https://github.com/rsvalerio/ops/commit/06a74a47a408b691e8db574456eb8f086b126d7f)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- update dependencies and test utilities - ([c0f55ef](https://github.com/rsvalerio/ops/commit/c0f55efbf174f31c7a80810f6366dc4667043c91)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.12.0](https://github.com/rsvalerio/ops/compare/c60e0fec6b4cf0099ea9bef877ff514742d59492..v0.12.0) - 2026-04-11
#### 🚀 Features
- (**commands**) add category field and grouped help output - ([ae14e44](https://github.com/rsvalerio/ops/commit/ae14e44b6f4abe495b1bead79a588500e4d04d09)) - [@rsvalerio](https://github.com/rsvalerio)
- (**commands**) add alias support for exec and composite commands - ([c60e0fe](https://github.com/rsvalerio/ops/commit/c60e0fec6b4cf0099ea9bef877ff514742d59492)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**hooks**) split pre-commit into run-before-commit and run-before-push - ([95319e9](https://github.com/rsvalerio/ops/commit/95319e94be79c441e69a5a9a06b22317dfe5a961)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**ci**) add verbose flag to test command - ([34d2674](https://github.com/rsvalerio/ops/commit/34d26745aaa98f54cc0e3339c79c8543f5ac2d3b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ci**) disable sccache wrapper in bump workflow - ([46844a4](https://github.com/rsvalerio/ops/commit/46844a4c17a8a8c1ff31066b5866b34d05cce68e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ci**) remove --verbose from ops - ([025178f](https://github.com/rsvalerio/ops/commit/025178f8595bc81187104f86fb435605b320c4ab)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) ensure all commands have a default category - ([4125a2a](https://github.com/rsvalerio/ops/commit/4125a2a25441193cd3fe734a17d1ff5044c12bcd)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- update Cargo and build configuration - ([78a04ae](https://github.com/rsvalerio/ops/commit/78a04ae1c4461ca364f13201542f9a3a43edef08)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- add sccache-action to build jobs for improved caching - ([52e6fbb](https://github.com/rsvalerio/ops/commit/52e6fbb52ff986f581d3e1a0b30ef2d871b523bb)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) extract build_runner and print_exec_spec, fix CommandId types - ([8144752](https://github.com/rsvalerio/ops/commit/814475278c05747708e3e134125da24a123d8f3b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) update commands for extension refactoring - ([f260734](https://github.com/rsvalerio/ops/commit/f2607341c40d214d88bf4b8fcc3ef82203fbf382)) - [@rsvalerio](https://github.com/rsvalerio)
- (**config**) extract loader and merge logic - ([f76224f](https://github.com/rsvalerio/ops/commit/f76224f9c80bd03afe42ee0f7b677538ef6cfd3c)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) update project identity and extension content - ([ea1baca](https://github.com/rsvalerio/ops/commit/ea1bacaa4a8a5676fd14300367d51c24e24251fd)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) extract modules and simplify extension system - ([66d0d5f](https://github.com/rsvalerio/ops/commit/66d0d5fb620c10e3ed7a71b4b6845e25853cd605)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) refactor command execution and display - ([eab6582](https://github.com/rsvalerio/ops/commit/eab6582adac19bd898ebfd34b81fb422d11d954a)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- remove not used files - ([28638e7](https://github.com/rsvalerio/ops/commit/28638e7033b2571d6f404277927a7257177b6c7c)) - [@rsvalerio](https://github.com/rsvalerio)
- add project management and backlog tooling - ([8a5be94](https://github.com/rsvalerio/ops/commit/8a5be943a1abad92aa876c730f3b38c52dbc5cdf)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🎨 Styling
- (**cli**) format print_categorized_help function - ([29c078b](https://github.com/rsvalerio/ops/commit/29c078be036a7f8933f4a1350d71e3286cf2d5e5)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.11.0](https://github.com/rsvalerio/ops/compare/65a421f791f9f910d01d481d49b10b505125564b..v0.11.0) - 2026-04-07
#### 🚀 Features
- (**about**) add generic multi-stack about extension - ([6ad34c3](https://github.com/rsvalerio/ops/commit/6ad34c3a2010905cdde4aa21a6a8fd6e1d8530f8)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-go**) add Go project identity extension stub - ([4be68c0](https://github.com/rsvalerio/ops/commit/4be68c02305ee47ea5d66aec59a6e59e85b03660)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-java**) add Java project identity extension stub - ([6658cd2](https://github.com/rsvalerio/ops/commit/6658cd26639749141dcab39d9e56d87ab90cd668)) - [@rsvalerio](https://github.com/rsvalerio)
- (**cli**) make about command stack-agnostic and group extension list by stack - ([8367e62](https://github.com/rsvalerio/ops/commit/8367e62e4fa6ab54eaf9418788e5203be27a6831)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add ProjectIdentity and AboutCard types - ([65a421f](https://github.com/rsvalerio/ops/commit/65a421f791f9f910d01d481d49b10b505125564b)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extension**) add optional stack field to ExtensionInfo and impl_extension! macro - ([8d2e1f8](https://github.com/rsvalerio/ops/commit/8d2e1f86849c738e1f0ac4e2d1b29482ca7d95d6)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-go**) parse local replace directives in go.mod - ([f5ec719](https://github.com/rsvalerio/ops/commit/f5ec7193282a406045b744de72e3b95cd9a03324)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**about**) document AboutCard layout, ProjectIdentity schema, and data flow - ([c7087e0](https://github.com/rsvalerio/ops/commit/c7087e0c5372b653b4badc0709af100236698042)) - [@rsvalerio](https://github.com/rsvalerio)
- update instructions and examples for verify/qa split - ([46406ff](https://github.com/rsvalerio/ops/commit/46406ff7636f1c95cae582bfe9e35c74757eee37)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**about**) simplify card layout to inline title · badge - ([8a15df5](https://github.com/rsvalerio/ops/commit/8a15df534ab9b23bdf8377dc848c2541c8f540da)) - [@rsvalerio](https://github.com/rsvalerio)
- (**about-rust**) rename ops-about to ops-about-rust and extract RustIdentityProvider - ([7dec318](https://github.com/rsvalerio/ops/commit/7dec318548b386389a3077303ee7c69e22ab1a3a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**commands**) split verify into static checks and qa into quality assurance - ([91396d7](https://github.com/rsvalerio/ops/commit/91396d7caa0f1447e198b78df1c9558381d1c8f2)) - [@rsvalerio](https://github.com/rsvalerio)
- (**extensions-rust**) tag all Rust extensions with Stack::Rust - ([4af433f](https://github.com/rsvalerio/ops/commit/4af433fd72f9ee5c3a7d19c988b3a2949680722d)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.10.0](https://github.com/rsvalerio/ops/compare/ef7bd75040bc49127d6091c90646bd3936f2a989..v0.10.0) - 2026-04-05
#### 🚀 Features
- (**cli**) add stack-java-maven and stack-java-gradle feature flags - ([b0bff7c](https://github.com/rsvalerio/ops/commit/b0bff7c6147811367996011182af85473a66dd49)) - [@rsvalerio](https://github.com/rsvalerio)
- (**core**) add java-maven and java-gradle stack detection and defaults - ([ef7bd75](https://github.com/rsvalerio/ops/commit/ef7bd75040bc49127d6091c90646bd3936f2a989)) - [@rsvalerio](https://github.com/rsvalerio)
- (**pre-commit**) interactive command selection during hook install - ([05a2c2c](https://github.com/rsvalerio/ops/commit/05a2c2ca0a20a353caf1775486f81eef850fd34e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cli**) show dynamic commands in top-level help output - ([a866521](https://github.com/rsvalerio/ops/commit/a8665215e014d318e2574408b7521357ab63ca39)) - [@rsvalerio](https://github.com/rsvalerio)
- (**pre-commit**) use temporary directory for command gathering tests - ([0910d5d](https://github.com/rsvalerio/ops/commit/0910d5d8cde52d93ca08460d680211ad981ea460)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.9.0](https://github.com/rsvalerio/ops/compare/455fe9f260512355eed3967cfe14a0e06b65dad1..v0.9.0) - 2026-04-05
#### 🚀 Features
- (**cli**) add verbose flag to show full stderr output on failure - ([ecf91df](https://github.com/rsvalerio/ops/commit/ecf91dff4f01192a07e6a31e40ced83ffd595278)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**deps**) update duplicate crates summary format and adjust test assertions - ([12a1a1e](https://github.com/rsvalerio/ops/commit/12a1a1eb669d5b06bf2bb739f21631fbfcffb56e)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**dist**) use unix-archive instead of deprecated compression key - ([89a047d](https://github.com/rsvalerio/ops/commit/89a047d35f705f24b459cc90c6a58ddb34b59c0c)) - [@rsvalerio](https://github.com/rsvalerio)
- make `ops des` command run before commiting - ([71c3ee6](https://github.com/rsvalerio/ops/commit/71c3ee64dedeb5b4c671167acc21ba77c8a6d9a2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- update release repo to rsvalerio/ops and re-enable deps job - ([455fe9f](https://github.com/rsvalerio/ops/commit/455fe9f260512355eed3967cfe14a0e06b65dad1)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.8.1](https://github.com/rsvalerio/ops/compare/8729f7b855bd617f9dc0d6473d7b4058a544514a..v0.8.1) - 2026-03-26
#### 🐛 Bug Fixes
- (**deps**) exclude duplicate crate bans from actionable issue checks - ([f4175bc](https://github.com/rsvalerio/ops/commit/f4175bc88a2dcadcfcc17961a9e0b8703b44b88e)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) update unicode-segmentation to 1.13.2 (1.13.1 was yanked) - ([d6997c0](https://github.com/rsvalerio/ops/commit/d6997c00ba51ac4436e5602ce3c83083af08fa13)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) fail with non-zero exit code when dependency issues are found - ([84137c3](https://github.com/rsvalerio/ops/commit/84137c3e36806f3bc62549b9c7f6231002856336)) - [@rsvalerio](https://github.com/rsvalerio)
- (**runner**) add terminal echo guard to suppress input echo during parallel execution - ([8729f7b](https://github.com/rsvalerio/ops/commit/8729f7b855bd617f9dc0d6473d7b4058a544514a)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- (**readme**) add backlog section with planned improvements - ([089d9d6](https://github.com/rsvalerio/ops/commit/089d9d683535aab9596618834e042f21b8afbcd5)) - [@rsvalerio](https://github.com/rsvalerio)
- (**releasing**) update workflow for PR-based flow with branch protection - ([6310c7e](https://github.com/rsvalerio/ops/commit/6310c7e059df5172ce0a4377709d1e3d93565734)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- (**dist**) drop powershell installer, switch to gzip compression - ([ab40024](https://github.com/rsvalerio/ops/commit/ab400244f570954deff0747a2e57a0170df7cc51)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- remove deps command from ci workflow - ([03bef71](https://github.com/rsvalerio/ops/commit/03bef71d68b5a7b57d844f7aff7d27120a2b08b0)) - [@rsvalerio](https://github.com/rsvalerio)
- remove deps command from pre-commit - ([1c73c7d](https://github.com/rsvalerio/ops/commit/1c73c7d385516e137652764d9e2743e165513f99)) - [@rsvalerio](https://github.com/rsvalerio)
- replace direct cargo calls with ops, split into 6 parallel jobs - ([db0d81b](https://github.com/rsvalerio/ops/commit/db0d81b86b0a87a67610600f3cfc1f1414b35f34)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- remove `[commands.deps]` from .ops.toml (default cmd now) - ([7a407fe](https://github.com/rsvalerio/ops/commit/7a407fe976c990cfc95b4b863ece0d94a2377f00)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.8.0](https://github.com/rsvalerio/ops/compare/744cf131812604d82bff48e0370fbc20e9db81df..v0.8.0) - 2026-03-25
#### 🚀 Features
- (**config**) make verify command run in parallel by default - ([85c04e5](https://github.com/rsvalerio/ops/commit/85c04e5dc22907eb1f44895209d994f7decf4b35)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**deps**) replace audit command with deps, show only totals for duplicates - ([6af4aa1](https://github.com/rsvalerio/ops/commit/6af4aa12bcdc2d80c9043168195990b5f14a23e1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**pre-commit**) skip checks when no staged files, add --all flag - ([4a5c910](https://github.com/rsvalerio/ops/commit/4a5c91041b9ca5a31aad1b35dd4568802f08125c)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**cargo-update**) add missing license field - ([43df7f7](https://github.com/rsvalerio/ops/commit/43df7f7e7ac3aef7c2724cb93d491330b8817dc9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**deps**) align section header spacing in deps report - ([64e9f6c](https://github.com/rsvalerio/ops/commit/64e9f6c14c508a9775dbec3201fa51f9988fb7b9)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**deps**) wire up deps extension to CLI - ([744cf13](https://github.com/rsvalerio/ops/commit/744cf131812604d82bff48e0370fbc20e9db81df)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
#### 🚜 Refactoring
- (**extensions**) auto-register extensions via linkme distributed slice - ([b52d5d2](https://github.com/rsvalerio/ops/commit/b52d5d2ea5613d12f042b9a320a85fa73e20a67c)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**deps**) bump duckdb to 1.10501 and update lockfile - ([bb368b7](https://github.com/rsvalerio/ops/commit/bb368b72288a98ab01cc71d86a2fe01ea3355523)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)

- - -

## [v0.7.0](https://github.com/rsvalerio/ops/compare/6d4a731944d2e07155efd84b4bb663f436be2b75..v0.7.0) - 2026-03-24
#### 🚀 Features
- (**cli**) wire pre-commit install subcommand and SKIP_OPS_VERIFY handling - ([239d25a](https://github.com/rsvalerio/ops/commit/239d25a468a55d86d79fae39edec1ebb490606f7)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**core**) add yellow and bold ANSI style helpers - ([362372a](https://github.com/rsvalerio/ops/commit/362372a05efd3c6889fe50253a3c23efa87e78cc)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**deps**) add deps extension and cargo-deny configuration - ([3c1c12e](https://github.com/rsvalerio/ops/commit/3c1c12e493b24d2f218285bdd50ef99c9da7e2bb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**extension**) add pre-commit hook management extension - ([0ca60e4](https://github.com/rsvalerio/ops/commit/0ca60e4a2b38b3d7070180166db42589b6d60edf)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**ops**) add audit and pre-commit commands to .ops.toml - ([6d4a731](https://github.com/rsvalerio/ops/commit/6d4a731944d2e07155efd84b4bb663f436be2b75)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**ci**) add --all-features flag to build, test, and check commands - ([dfe9a5a](https://github.com/rsvalerio/ops/commit/dfe9a5ac0b3e9023e694a9d8664d43958b6c6c5a)) - [@rsvalerio](https://github.com/rsvalerio)
- (**ci**) enable --all-features in check and clippy jobs - ([3518bdc](https://github.com/rsvalerio/ops/commit/3518bdc03d1845d979e003e95217ffcde1097ded)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**dashboard**) remove leftover skip_updates references - ([1c01ba1](https://github.com/rsvalerio/ops/commit/1c01ba15d2df6605c0145fa4275ab849bb6acda2)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**workflows**) update token var name on bump workflow - ([1654b97](https://github.com/rsvalerio/ops/commit/1654b972995b3df147a093af14d89ad1b71f6cf1)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**dashboard**) remove updates section and related functionality - ([4d64913](https://github.com/rsvalerio/ops/commit/4d6491306e458a3fc7185b0fb305084a7b852262)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- (**dependencies**) remove unused ops-core dependency from pre-commit extension - ([6c484c7](https://github.com/rsvalerio/ops/commit/6c484c784bf1df696d3af28a3ae421da68167d14)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) remove unused ops-cargo-update dependency from Cargo.lock - ([a287a0d](https://github.com/rsvalerio/ops/commit/a287a0dde586b7d0bc1a3e8741ed6f4d5d36aee1)) - [@rsvalerio](https://github.com/rsvalerio)
- (**deps**) bump duckdb from 1.4 to 1.10500 - ([42e5984](https://github.com/rsvalerio/ops/commit/42e5984003318bd025ac85fdd39ffbd0c5626907)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- centralize license = Apache-2.0 via workspace inheritance - ([763b2c0](https://github.com/rsvalerio/ops/commit/763b2c045cbef189052d64ded6757f5859bd1bef)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)

- - -

## [v0.6.0](https://github.com/rsvalerio/ops/compare/c3843f36dee8e7929871521ed73e74ef114e9da2..v0.6.0) - 2026-03-21
#### 🚀 Features
- (**cli**) enhance command help display with dynamic commands - ([303027e](https://github.com/rsvalerio/ops/commit/303027e3f24bd7de53a2b3756def8846978eed2b)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**core**) add help text to stack default commands - ([5fe7505](https://github.com/rsvalerio/ops/commit/5fe75058c5f8e6f4fe7d1db28eeda10c0de5fa4e)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**core**) add help field to CommandSpec for user-facing descriptions - ([d38c7c4](https://github.com/rsvalerio/ops/commit/d38c7c41bd9381ca27f98df767d3d6f0056406cf)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- add left padding configuration to theme for improved output formatting - ([c3843f3](https://github.com/rsvalerio/ops/commit/c3843f36dee8e7929871521ed73e74ef114e9da2)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- (**cli**) slim main.rs to thin orchestrator - ([0421586](https://github.com/rsvalerio/ops/commit/0421586c680d47068a2b8688c9ac59db90455bf8)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**cli**) move CwdGuard to test_utils module - ([71ef4b5](https://github.com/rsvalerio/ops/commit/71ef4b5e89634fee6f00b3d6e121e33ce6479598)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
- (**cli**) extract args, init_cmd, and run_cmd modules - ([1f22863](https://github.com/rsvalerio/ops/commit/1f228633cb0183cefaf64b91ba317e97f3cb24bb)) - [@rsvalerio](https://github.com/rsvalerio), Claude Opus 4.6 (1M context)
#### ⚙️ Miscellaneous
- (**dependencies**) update package versions and remove unused dependencies - ([f6098dc](https://github.com/rsvalerio/ops/commit/f6098dc8feb34ed1e261c7d7e47af41e239fcdc1)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.5.0](https://github.com/rsvalerio/ops/compare/1c8dbf2a49e162e7b52bf2b118d9b98d3c6cc20d..v0.5.0) - 2026-03-19
#### 🚀 Features
- enhance progress display with footer and summary updates - ([42e2070](https://github.com/rsvalerio/ops/commit/42e20705ec76c3a93e406c5eb27436c57af99717)) - [@rsvalerio](https://github.com/rsvalerio)
#### 📚 Documentation
- clarify summary separator and footer details in progress display section - ([90b7955](https://github.com/rsvalerio/ops/commit/90b7955d1a1f00fdcc2e7517822d10ba6f0d8afe)) - [@rsvalerio](https://github.com/rsvalerio)
- update human docs to reflect actual codebase - ([4a86871](https://github.com/rsvalerio/ops/commit/4a868712a11f9759aa643fe81d7b3e3c43cb52e4)) - [@rsvalerio](https://github.com/rsvalerio)
- update AI agents docs to reflect actual codebase - ([1c8dbf2](https://github.com/rsvalerio/ops/commit/1c8dbf2a49e162e7b52bf2b118d9b98d3c6cc20d)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- include ops config file with extra install command - ([9b6a38c](https://github.com/rsvalerio/ops/commit/9b6a38cb01bfdcdfad7c29205eca30a2e8bd0bdd)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- remove additional commands help polution on help page - ([752eb7f](https://github.com/rsvalerio/ops/commit/752eb7fd2378c047dc3a47d19319a5d81056c1e3)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🎨 Styling
- switch ops theme from compact to classic - ([caca6f3](https://github.com/rsvalerio/ops/commit/caca6f3e4e494b9050e6bb25d089d11459bee342)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.4.0](https://github.com/rsvalerio/ops/compare/63a83923fca0391722cd3252a08d49c5af4c1691..v0.4.0) - 2026-03-17
#### 📚 Documentation
- Add Apache License 2.0 - ([63a8392](https://github.com/rsvalerio/ops/commit/63a83923fca0391722cd3252a08d49c5af4c1691)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚀 Features
- output horizontal size is now calculate and default to 90% - ([e4f2aeb](https://github.com/rsvalerio/ops/commit/e4f2aebc5bf682764e2af7530e1bb8cc22b6a530)) - [@rsvalerio](https://github.com/rsvalerio)
- add new-command, that auto parses a cmd line and auto gen config - ([8914f44](https://github.com/rsvalerio/ops/commit/8914f44f25de561eea8c495974c7fbb6bd9e5fb5)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.3.0](https://github.com/rsvalerio/ops/compare/f90818cba3f5a930bc366bc0c19ff6037c019524..v0.3.0) - 2026-03-16
#### 🚀 Features
- ![BREAKING](https://img.shields.io/badge/BREAKING-red) rename from cargo-ops to ops across the project - ([f90818c](https://github.com/rsvalerio/ops/commit/f90818cba3f5a930bc366bc0c19ff6037c019524)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.2.0](https://github.com/rsvalerio/ops/compare/886d1d668d2f1555b786dc6744c6d6836091b47e..v0.2.0) - 2026-03-15
#### 🚀 Features
- enhance `init` command to support section flags for output, themes, and commands - ([886d1d6](https://github.com/rsvalerio/ops/commit/886d1d668d2f1555b786dc6744c6d6836091b47e)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

## [v0.1.0](https://github.com/rsvalerio/ops/compare/d14be6022c65611539891e7d228d142eda49e6eb..v0.1.0) - 2026-03-15
#### 📚 Documentation
- update docs for humans and agents - ([a3abefb](https://github.com/rsvalerio/ops/commit/a3abefb0420debe11f1537c71e3418a8454a4d36)) - [@rsvalerio](https://github.com/rsvalerio)
- add full historical changelog - ([2a53663](https://github.com/rsvalerio/ops/commit/2a53663d4aa4e4453787aab6e44cc9ce3aa8ca84)) - [@rsvalerio](https://github.com/rsvalerio)
- update license in README to Apache-2.0 - ([e2ddc17](https://github.com/rsvalerio/ops/commit/e2ddc17f8298f5694a02c45b3ec281431442f799)) - [@rsvalerio](https://github.com/rsvalerio)
- update documentation for workspace structure - ([e9e1760](https://github.com/rsvalerio/ops/commit/e9e1760dfcc0d03a2b02f9c8c5ee22c1a0fc12d1)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚀 Features
- using cocogitto instead of release-plz as release management tool - ([de24ac2](https://github.com/rsvalerio/ops/commit/de24ac20d8beeae0f0ea88d6faffc9345bb1a786)) - [@rsvalerio](https://github.com/rsvalerio)
- add dashboard command whowing  comprehensive project info - ([a1a0990](https://github.com/rsvalerio/ops/commit/a1a09908124b90ed3af769c0ec16d0923cb6d43e)) - [@rsvalerio](https://github.com/rsvalerio)
- increase maximum description lines for crate cards from 2 to 3 - ([79db87e](https://github.com/rsvalerio/ops/commit/79db87ed456dd5be1bfd71b95be0fd04b0aa8bc2)) - [@rsvalerio](https://github.com/rsvalerio)
- add duckdb and tokei extensions - ([1abae1e](https://github.com/rsvalerio/ops/commit/1abae1e5077442c8ba9fb0b3e3a8cc1c0f109a99)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🐛 Bug Fixes
- (**ci**) install cocogitto alongside cargo-edit on workflow - ([217c9b3](https://github.com/rsvalerio/ops/commit/217c9b3a38c9991148a9c958aa331b173452227e)) - [@rsvalerio](https://github.com/rsvalerio)
- remove changelog to let cog re-generatr it - ([ee4b23c](https://github.com/rsvalerio/ops/commit/ee4b23c308d8ddc6fdebaec35e6e4e63ead3db10)) - [@rsvalerio](https://github.com/rsvalerio)
- fix debug log arg pos - ([51f8776](https://github.com/rsvalerio/ops/commit/51f87767c033ac9e445ea1e1dd8c826f3e097a25)) - [@rsvalerio](https://github.com/rsvalerio)
- enable debug log on cog bump - ([9462e2d](https://github.com/rsvalerio/ops/commit/9462e2de1d9f8aaf3e3379f748306b66a0779e51)) - [@rsvalerio](https://github.com/rsvalerio)
- cog release, by using cog action directly - ([23d6d3c](https://github.com/rsvalerio/ops/commit/23d6d3cbe22916751e16df660a8e0eee22a2bf1b)) - [@rsvalerio](https://github.com/rsvalerio)
- clippy findings - ([7117b84](https://github.com/rsvalerio/ops/commit/7117b84250ea1e124c5608edf0c71325002a1694)) - [@rsvalerio](https://github.com/rsvalerio)
- use branch name instead of commit SHA in release-plz workflow - ([43234ec](https://github.com/rsvalerio/ops/commit/43234ec1aba8033ff4329ad3b29c26a0dd453c54)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🧪 Testing
- update integration tests for workspace - ([2bcf937](https://github.com/rsvalerio/ops/commit/2bcf93781e6c67c410bba5a0e3863ceebfa9bca6)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔧 Build System
- setup cargo workspace structure - ([1113e3d](https://github.com/rsvalerio/ops/commit/1113e3d9dd4198660439e4087b25bf5e0c7ec5f5)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🔄 CI/CD
- use actions-rust-lang/setup-rust-toolchain - ([f6967a7](https://github.com/rsvalerio/ops/commit/f6967a71e6b40c0c81bfda782dafae43be8d1523)) - [@rsvalerio](https://github.com/rsvalerio)
- switch to rust-lang/setup-rust action - ([afaf494](https://github.com/rsvalerio/ops/commit/afaf494c5e1f6200ad8dfee3193bc8edc863bd1f)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🚜 Refactoring
- move rust extensions to extensions-rust/ - ([62af0fb](https://github.com/rsvalerio/ops/commit/62af0fb679ef0c2c70b919a730aa7446d78d0794)) - [@rsvalerio](https://github.com/rsvalerio)
- extract cli binary crate - ([152351f](https://github.com/rsvalerio/ops/commit/152351f534cddd649c59d6456f3765bee4267724)) - [@rsvalerio](https://github.com/rsvalerio)
- extract extension trait crate - ([4bede57](https://github.com/rsvalerio/ops/commit/4bede5785789d9e7ef7e8ebf724d63d41110c2a6)) - [@rsvalerio](https://github.com/rsvalerio)
- extract theme crate - ([f8aae47](https://github.com/rsvalerio/ops/commit/f8aae47dd5d0d144de16fe2cb08f31caa46ec529)) - [@rsvalerio](https://github.com/rsvalerio)
- extract runner crate for command execution - ([8e42d72](https://github.com/rsvalerio/ops/commit/8e42d7263d7d6690def371b087bfc9afa5863433)) - [@rsvalerio](https://github.com/rsvalerio)
- extract core library crate - ([a19bc64](https://github.com/rsvalerio/ops/commit/a19bc64315654f0e2b130e567b63057896676074)) - [@rsvalerio](https://github.com/rsvalerio)
- introduce ansi_style! macro - ([884de2f](https://github.com/rsvalerio/ops/commit/884de2f6c060a6f8a7e47c4cb3fb13d0c1d27078)) - [@rsvalerio](https://github.com/rsvalerio)
- use toml_edit for theme config - ([c898e98](https://github.com/rsvalerio/ops/commit/c898e98094697083d8d0c4888b909df6c3d9e1ce)) - [@rsvalerio](https://github.com/rsvalerio)
- use strum derives for Stack enum - ([5fb8555](https://github.com/rsvalerio/ops/commit/5fb855564774e6cd853659ff5cea07c2fbf6ef50)) - [@rsvalerio](https://github.com/rsvalerio)
- restructure as cargo workspace with extensions - ([d14be60](https://github.com/rsvalerio/ops/commit/d14be6022c65611539891e7d228d142eda49e6eb)) - [@rsvalerio](https://github.com/rsvalerio)
#### ⚙️ Miscellaneous
- disable GitHub releases on release-plz, let cargo dist do - ([1f0d368](https://github.com/rsvalerio/ops/commit/1f0d368657a5ef53afe642ec509760d0e0e042ad)) - [@rsvalerio](https://github.com/rsvalerio)
- set publish flag to false in all Cargo.toml files for core, extensions, and rust extensions - ([b81a280](https://github.com/rsvalerio/ops/commit/b81a280f90f2a6760aa0421d4f020f053b7cc208)) - [@rsvalerio](https://github.com/rsvalerio)
- refine release workflow conditions and concurrency settings - ([1ede1f1](https://github.com/rsvalerio/ops/commit/1ede1f1adb88be247489f98c1d4d592ac54d484e)) - [@rsvalerio](https://github.com/rsvalerio)
- specify single changelog path in release configuration - ([eca518f](https://github.com/rsvalerio/ops/commit/eca518f53a92d3232518ac50682d2d71281070bf)) - [@rsvalerio](https://github.com/rsvalerio)
- modify release workflow to trigger on successful CI completion - ([d613bce](https://github.com/rsvalerio/ops/commit/d613bce75e5147904ae13181129d1afd58fd7588)) - [@rsvalerio](https://github.com/rsvalerio)
- add protection for breaking changes in changelog configuration - ([0ac1aa9](https://github.com/rsvalerio/ops/commit/0ac1aa90faa2354e470005a4c8690e3ba2512c7e)) - [@rsvalerio](https://github.com/rsvalerio)
- update quinn-proto to version 0.11.14 and add audit configuration - ([832d66d](https://github.com/rsvalerio/ops/commit/832d66da9bf218795523ba352eb1cabecec2eca8)) - [@rsvalerio](https://github.com/rsvalerio)
- update changelog commit preprocessors to clean up commit messages - ([142b8b1](https://github.com/rsvalerio/ops/commit/142b8b19b42ccbae4bf4ce98531fe8b396aad64c)) - [@rsvalerio](https://github.com/rsvalerio)
- remove unused Cargo configuration file - ([c0934aa](https://github.com/rsvalerio/ops/commit/c0934aa85b1fe67c5d0f5e0ef39327622644210e)) - [@rsvalerio](https://github.com/rsvalerio)
- add configuration for automated releases and update documentation - ([ad3f945](https://github.com/rsvalerio/ops/commit/ad3f945ec1490df2b677555e34a162efc6b1eda3)) - [@rsvalerio](https://github.com/rsvalerio)
- update gitignore, remove tool-versions - ([d2df16a](https://github.com/rsvalerio/ops/commit/d2df16a3ce86b5fa81101803bc85b46674433204)) - [@rsvalerio](https://github.com/rsvalerio)
#### 🎨 Styling
- format code - ([fa7a174](https://github.com/rsvalerio/ops/commit/fa7a17499fddd4d3d64b390c26b57e44af625b39)) - [@rsvalerio](https://github.com/rsvalerio)

- - -

Changelog generated by [cocogitto](https://github.com/cocogitto/cocogitto).
