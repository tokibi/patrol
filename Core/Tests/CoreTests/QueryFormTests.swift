import Foundation
import XCTest
import Core

final class QueryFormTests: XCTestCase {
    func testBuildQueryForTeamRule() {
        var form = QueryForm()
        form.kind = .pullRequest
        form.involvement = .reviewRequested
        form.includeLabels = ["need_review"]

        XCTAssertEqual(form.buildQuery(), "is:open is:pr review-requested:@me label:need_review")
    }

    func testBuildQueryWithExcludeLabelsAndRepo() {
        var form = QueryForm()
        form.kind = .issue
        form.involvement = .assigned
        form.excludeLabels = ["wontfix"]
        form.repo = "sakurainc/eureco"

        XCTAssertEqual(form.buildQuery(), "is:open is:issue assignee:@me -label:wontfix repo:sakurainc/eureco")
    }

    func testBuildQueryKeepsOrgQualifierAsIs() {
        var form = QueryForm()
        form.involvement = .authored
        form.repo = "org:sakurainc"

        XCTAssertEqual(form.buildQuery(), "is:open is:pr author:@me org:sakurainc")
    }

    func testBuildQueryWithoutInvolvement() {
        var form = QueryForm()
        form.involvement = nil
        form.includeLabels = ["need_review"]

        XCTAssertEqual(form.buildQuery(), "is:open is:pr label:need_review")
    }

    func testParsingRoundTripsBuiltQueries() {
        let forms: [QueryForm] = [
            QueryForm(),
            {
                var f = QueryForm()
                f.kind = .issue
                f.involvement = .mentioned
                f.includeLabels = ["bug", "p1"]
                f.excludeLabels = ["wontfix"]
                f.repo = "o/r"
                return f
            }(),
            {
                var f = QueryForm()
                f.involvement = nil
                f.includeLabels = ["need_review"]
                return f
            }(),
        ]
        for form in forms {
            XCTAssertEqual(QueryForm(parsing: form.buildQuery()), form)
        }
    }

    func testParsesPresetQueries() {
        XCTAssertNotNil(QueryForm(parsing: "is:open is:pr review-requested:@me"))
        XCTAssertNotNil(QueryForm(parsing: "is:open is:pr author:@me"))
        XCTAssertNotNil(QueryForm(parsing: "is:open is:issue assignee:@me"))
    }

    func testUnrepresentableQueriesReturnNil() {
        XCTAssertNil(QueryForm(parsing: "is:open is:pr review-requested:@me team:foo"),
                     "未知の修飾子")
        XCTAssertNil(QueryForm(parsing: #"is:open is:pr author:@me label:"foo bar""#),
                     "引用符付きラベル")
        XCTAssertNil(QueryForm(parsing: "is:open is:pr author:@me assignee:@me"),
                     "対象が2つ")
        XCTAssertNil(QueryForm(parsing: "is:pr author:@me"),
                     "is:openなし")
    }
}
