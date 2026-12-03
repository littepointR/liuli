//! Product copy and presentation choices shared by headless, desktop and board consumers.
use liuli::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locale {
    #[default]
    English,
    #[cfg(feature = "international")]
    LongEnglish,
    #[cfg(feature = "international")]
    Chinese,
    #[cfg(feature = "international")]
    Arabic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presentation {
    pub locale: Locale,
    pub dark: bool,
    pub large_text: bool,
}

impl Locale {
    pub const fn direction(self) -> LayoutDir {
        #[cfg(feature = "international")]
        if matches!(self, Self::Arabic) {
            return LayoutDir::Rtl;
        }
        LayoutDir::Ltr
    }

    pub fn months(self) -> &'static [&'static str; 12] {
        match self {
            Self::English => &[
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            #[cfg(feature = "international")]
            Self::LongEnglish => &[
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
            #[cfg(feature = "international")]
            Self::Chinese => &[
                "一月",
                "二月",
                "三月",
                "四月",
                "五月",
                "六月",
                "七月",
                "八月",
                "九月",
                "十月",
                "十一月",
                "十二月",
            ],
            #[cfg(feature = "international")]
            Self::Arabic => &[
                "يناير",
                "فبراير",
                "مارس",
                "أبريل",
                "مايو",
                "يونيو",
                "يوليو",
                "أغسطس",
                "سبتمبر",
                "أكتوبر",
                "نوفمبر",
                "ديسمبر",
            ],
        }
    }

    pub fn weekdays(self) -> &'static [&'static str; 7] {
        match self {
            Self::English => &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
            #[cfg(feature = "international")]
            Self::LongEnglish => &[
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ],
            #[cfg(feature = "international")]
            Self::Chinese => &["周一", "周二", "周三", "周四", "周五", "周六", "周日"],
            #[cfg(feature = "international")]
            Self::Arabic => &["اثنين", "ثلاثاء", "أربعاء", "خميس", "جمعة", "سبت", "أحد"],
        }
    }

    #[cfg(feature = "international")]
    pub(crate) fn keyboard_labels(self) -> liuli_widgets::ime::SoftKeyLabels<'static> {
        use liuli_widgets::ime::SoftKeyLabels;
        match self {
            Self::Arabic => SoftKeyLabels {
                done: "تم",
                space: "مسافة",
                backspace: "حذف",
                clear: "محو",
                symbols: "#+=",
                shift: "^",
                shift_active: "^^",
                ..SoftKeyLabels::DEFAULT
            },
            Self::Chinese => SoftKeyLabels {
                done: "完成",
                space: "空格",
                backspace: "删",
                clear: "清",
                pinyin: "拼",
                symbols: "符",
                shift: "大",
                shift_active: "小",
                zh_en: "中/英",
                en_zh: "英/中",
                ..SoftKeyLabels::DEFAULT
            },
            _ => SoftKeyLabels::DEFAULT,
        }
    }

    pub fn text(self, english: &'static str) -> &'static str {
        #[cfg(feature = "international")]
        {
            let column = match self {
                Self::English => return english,
                Self::LongEnglish => 0,
                Self::Chinese => 1,
                Self::Arabic => 2,
            };
            let forms = match english {
                "Profile" => ["Personal profile", "个人资料", "الملف الشخصي"],
                "Analytics" => ["Activity analytics", "数据分析", "التحليلات"],
                "Shop" => ["Online storefront", "商店", "المتجر"],
                "Color" => ["Palette", "配色", "اللون"],
                "Ocean" => ["Ocean blue", "海蓝", "البحر"],
                "Leaf" => ["Leaf green", "叶绿", "الأوراق"],
                "Plum" => ["Plum purple", "梅紫", "البرقوق"],
                "Elena Smith" => ["Elena Smith", "李明", "ليلى علي"],
                "Embedded systems designer" => [
                    "Product designer for embedded control systems",
                    "嵌入式系统设计师",
                    "مصممة أنظمة مدمجة",
                ],
                "Log out" => ["Sign out of account", "退出账户", "تسجيل الخروج"],
                "Invite" => ["Invite a colleague", "邀请同事", "دعوة زميل"],
                "Your profile" => ["Your personal details", "个人信息", "بياناتك الشخصية"],
                "User name" => ["Public display name", "用户名", "اسم المستخدم"],
                "Your name" => ["Enter your full name", "输入姓名", "اكتب اسمك"],
                "Password" => ["Account password", "密码", "كلمة المرور"],
                "Min. 8 chars." => [
                    "At least eight characters",
                    "至少八个字符",
                    "ثمانية أحرف على الأقل",
                ],
                "Gender" => ["Gender identity", "性别", "الجنس"],
                "Male" => ["Male", "男", "ذكر"],
                "Female" => ["Female", "女", "أنثى"],
                "Other" => ["Other", "其他", "أخرى"],
                "Birthday" => ["Date of birth", "出生日期", "تاريخ الميلاد"],
                "-1 yr" => ["Previous year", "上一年", "العام السابق"],
                "+1 yr" => ["Following year", "下一年", "العام التالي"],
                "Cancel" => ["Discard changes", "取消", "إلغاء"],
                "Apply" => ["Confirm selection", "确定", "تأكيد"],
                "Your skills" => ["Professional skills", "职业技能", "مهاراتك"],
                "Experience" => ["Relevant experience", "相关经验", "الخبرة"],
                "Team player" => ["Collaborative teamwork", "团队协作", "العمل الجماعي"],
                "Hard-working" => ["Persistent and dedicated", "勤奋认真", "الاجتهاد"],
                "Revenue" => ["Revenue by sales channel", "渠道收入", "إيرادات المبيعات"],
                "Unique visitors" => ["Individual visitor activity", "独立访客", "الزوار الفريدون"],
                "Monthly target" => ["Progress towards monthly goals", "月度目标", "أهداف الشهر"],
                "Sessions" => ["Sessions by device type", "设备访问", "جلسات الأجهزة"],
                "Network speed" => ["Current network throughput", "网络速度", "سرعة الشبكة"],
                "Sales" => ["Sales", "销售", "المبيعات"],
                "Orders" => ["Orders", "订单", "الطلبات"],
                "Visits" => ["Visits", "访问", "الزيارات"],
                "Desktop" => ["Desktop", "电脑", "حاسوب"],
                "Tablet" => ["Tablet", "平板", "لوحي"],
                "Mobile" => ["Mobile", "手机", "هاتف"],
                "Mbps" => ["Mbps", "兆比特/秒", "ميغابت/ث"],
                "Retail" => ["In-store purchases", "门店", "المتاجر"],
                "Online" => ["Online purchases", "线上", "الإنترنت"],
                "Visitors" => ["Individual visitors", "访客", "الزوار"],
                "Clothes" => ["Clothing and apparel", "服装", "ملابس"],
                "Books" => ["Printed books", "图书", "كتب"],
                " orders" => [" orders", " 单", " طلب"],
                " visits" => [" visits", " 次", " زيارة"],
                "Monthly summary" => ["Monthly performance summary", "本月概览", "ملخص الشهر"],
                "8-15 July, 2021" => [
                    "8 to 15 July, 2021",
                    "2021年7月8日至15日",
                    "٨–١٥ يوليو ٢٠٢١",
                ],
                "$27,123.25" => ["USD 27,123.25", "27,123.25 美元", "٢٧٬١٢٣٫٢٥ دولار"],
                "17% growth this week" => [
                    "17% increase compared with last week",
                    "本周增长 17%",
                    "نمو أسبوعي ١٧٪",
                ],
                "Sales by category" => {
                    ["Sales by merchandise category", "分类销售", "مبيعات الفئات"]
                }
                "Top products" => ["Best-selling products", "热销商品", "المنتجات الرائجة"],
                "Blue T-shirt" => [
                    "Blue short-sleeved cotton T-shirt",
                    "蓝色短袖上衣",
                    "قميص قطني أزرق",
                ],
                "$722" => ["USD 722.00", "722 美元", "٧٢٢ دولار"],
                "$411" => ["USD 411.00", "411 美元", "٤١١ دولار"],
                "$917" => ["USD 917.00", "917 美元", "٩١٧ دولار"],
                "$64" => ["USD 64.00", "64 美元", "٦٤ دولار"],
                "$805" => ["USD 805.00", "805 美元", "٨٠٥ دولار"],
                "Notifications" => ["Notification preferences", "消息通知", "الإشعارات"],
                "Item purchased" => ["An item has been purchased", "已购商品", "شراء منتج"],
                "New connection" => ["New professional connection", "新联系人", "جهة اتصال جديدة"],
                "New subscriber" => ["New subscription received", "新增订阅", "اشتراك جديد"],
                "New message" => ["New message received", "新消息", "رسالة جديدة"],
                "Milestone reached" => ["A milestone has been reached", "达成目标", "تحقيق هدف"],
                "Out of stock" => [
                    "Product is currently unavailable",
                    "库存不足",
                    "نفاد المخزون",
                ],
                _ => return english,
            };
            forms[column]
        }
        #[cfg(not(feature = "international"))]
        {
            english
        }
    }
}
